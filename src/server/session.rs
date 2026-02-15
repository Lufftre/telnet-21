use std::sync::Arc;

use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use tokio::net::TcpStream;
use tokio::sync::{oneshot, watch};

use crate::common::config::ServerConfig;
use crate::game::table::{SeatId, TableState};
use crate::protocol::codec::TelnetEvent;
use crate::server::connection::Connection;
use crate::server::error::ServerError;
use crate::server::table_actor::{TableCommand, TableHandle};
use crate::server::terminal::{SharedBuffer, TerminalWriter};
use crate::tui::input::{map_to_table_command, parse_key, InputResult};
use crate::tui::render::render_table;

/// A player's session — bridges a TCP connection to the shared table actor.
///
/// The session no longer owns game state. It reads state from a watch channel
/// and sends commands to the table actor via an mpsc channel.
pub struct Session {
    connection: Connection,
    terminal: Terminal<CrosstermBackend<TerminalWriter>>,
    render_buffer: SharedBuffer,
    /// This player's seat at the table.
    seat_id: SeatId,
    /// Handle to send commands to the table actor.
    table_handle: TableHandle,
    /// Receiver for table state updates.
    state_rx: watch::Receiver<Arc<TableState>>,
    /// Local bet input buffer (not part of table state).
    bet_input: String,
    config: ServerConfig,
}

impl Session {
    /// Create a new session from a TCP stream and table handle.
    ///
    /// Negotiates telnet, joins the table, and sets up the terminal.
    pub async fn new(
        stream: TcpStream,
        config: ServerConfig,
        table_handle: TableHandle,
    ) -> Result<Self, ServerError> {
        let mut connection = Connection::new(stream);
        connection.negotiate().await?;

        let (width, height) = connection.terminal_size();
        let render_buffer = SharedBuffer::new();
        let writer = TerminalWriter::new(render_buffer.clone());
        let backend = CrosstermBackend::new(writer);
        let mut terminal = Terminal::new(backend)?;
        terminal.resize(ratatui::layout::Rect::new(0, 0, width, height))?;

        // Request a seat at the table
        let (respond_tx, respond_rx) = oneshot::channel();
        table_handle
            .send(TableCommand::Join {
                name: "Player".to_string(),
                respond: respond_tx,
            })
            .await
            .map_err(|_| ServerError::Disconnected)?;

        let join_result = respond_rx
            .await
            .map_err(|_| ServerError::Disconnected)?
            .map_err(|_| ServerError::TableFull)?;

        let state_rx = table_handle.subscribe();

        Ok(Self {
            connection,
            terminal,
            render_buffer,
            seat_id: join_result.seat,
            table_handle,
            state_rx,
            bet_input: String::new(),
            config,
        })
    }

    /// Run the session loop.
    ///
    /// Uses `tokio::select!` to react to both table state changes (re-render)
    /// and client input (translate to table commands).
    pub async fn run(&mut self) -> Result<(), ServerError> {
        // Initial render
        self.render().await?;

        loop {
            tokio::select! {
                // Table state changed — re-render
                result = self.state_rx.changed() => {
                    match result {
                        Ok(()) => self.render().await?,
                        Err(_) => return Ok(()), // Table actor shut down
                    }
                }
                // Input from the client
                event = self.connection.read_event() => {
                    match event {
                        Ok(TelnetEvent::Data(data)) => {
                            if self.handle_input(&data).await? {
                                break; // Quit
                            }
                        }
                        Ok(TelnetEvent::Resize { width, height }) => {
                            self.terminal
                                .resize(ratatui::layout::Rect::new(0, 0, width, height))?;
                            self.render().await?;
                        }
                        Ok(TelnetEvent::Command(_)) => {}
                        Err(e) => {
                            tracing::info!("client disconnected: {}", e);
                            break;
                        }
                    }
                }
            }
        }

        // Clean up — leave the table
        let _ = self
            .table_handle
            .send(TableCommand::Leave {
                seat: self.seat_id,
            })
            .await;

        Ok(())
    }

    /// Handle raw input data. Returns `true` if the session should end (quit).
    async fn handle_input(&mut self, data: &[u8]) -> Result<bool, ServerError> {
        let state = self.table_handle.current_state();
        let keys = parse_key(data);

        for key in &keys {
            let cmd = map_to_table_command(key, &state, self.seat_id, &self.bet_input);

            match cmd {
                Some(InputResult::Quit) => return Ok(true),
                Some(InputResult::BetDigit(c)) => {
                    if self.bet_input.len() < 6 {
                        self.bet_input.push(c);
                    }
                    self.render().await?;
                }
                Some(InputResult::BetBackspace) => {
                    self.bet_input.pop();
                    self.render().await?;
                }
                Some(InputResult::TableAction(action)) => {
                    // Validate bet range before sending
                    if let crate::game::table::TableAction::PlaceBet(amount) = &action
                        && (*amount < self.config.min_bet || *amount > self.config.max_bet)
                    {
                        // Don't send invalid bets — just clear and re-render
                        self.bet_input.clear();
                        self.render().await?;
                        continue;
                    }
                    self.table_handle
                        .send(TableCommand::Action {
                            seat: self.seat_id,
                            action,
                        })
                        .await
                        .map_err(|_| ServerError::Disconnected)?;
                    self.bet_input.clear();
                }
                None => {}
            }
        }

        Ok(false)
    }

    /// Render the current table state and send the output to the client.
    async fn render(&mut self) -> Result<(), ServerError> {
        let state = self.table_handle.current_state();
        let seat_id = self.seat_id;
        let bet_input = self.bet_input.clone();

        self.terminal.draw(|frame| {
            render_table(frame, &state, seat_id, &bet_input);
        })?;

        let bytes = self.render_buffer.take();
        if !bytes.is_empty() {
            self.connection
                .write_all(&bytes)
                .await
                .map_err(ServerError::Io)?;
        }

        Ok(())
    }
}
