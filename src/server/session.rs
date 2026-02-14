use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use rand::SeedableRng;
use tokio::net::TcpStream;

use crate::common::config::ServerConfig;
use crate::game::actions::{process_action, PlayerAction};
use crate::game::state::GameState;
use crate::protocol::codec::TelnetEvent;
use crate::server::connection::Connection;
use crate::server::error::ServerError;
use crate::server::terminal::{SharedBuffer, TerminalWriter};
use crate::tui::input::{map_to_command, parse_key, GameCommand};
use crate::tui::render::render_game;

/// A single player's game session.
///
/// Owns the connection, terminal, and game state. Runs the main
/// render → input → process loop until the player disconnects or quits.
pub struct Session {
    connection: Connection,
    terminal: Terminal<CrosstermBackend<TerminalWriter>>,
    render_buffer: SharedBuffer,
    game_state: GameState,
    rng: rand::rngs::StdRng,
    bet_input: String,
    config: ServerConfig,
}

impl Session {
    /// Create a new session from a TCP stream.
    pub async fn new(stream: TcpStream, config: ServerConfig) -> Result<Self, ServerError> {
        let mut connection = Connection::new(stream);
        connection.negotiate().await?;

        let (width, height) = connection.terminal_size();
        let render_buffer = SharedBuffer::new();
        let writer = TerminalWriter::new(render_buffer.clone());
        let backend = CrosstermBackend::new(writer);
        let mut terminal = Terminal::new(backend)?;
        terminal.resize(ratatui::layout::Rect::new(0, 0, width, height))?;

        let mut rng = rand::rngs::StdRng::from_os_rng();
        let game_state = GameState::new(config.starting_chips, &mut rng);

        Ok(Self {
            connection,
            terminal,
            render_buffer,
            game_state,
            rng,
            bet_input: String::new(),
            config,
        })
    }

    /// Run the session loop: render → input → process → repeat.
    pub async fn run(&mut self) -> Result<(), ServerError> {
        // Initial render
        self.render().await?;

        loop {
            // Read next event from the connection
            let event = match self.connection.read_event().await {
                Ok(event) => event,
                Err(e) => {
                    tracing::info!("client disconnected: {}", e);
                    return Ok(());
                }
            };

            match event {
                TelnetEvent::Data(data) => {
                    let keys = parse_key(&data);
                    for key in &keys {
                        let cmd = map_to_command(
                            key,
                            &self.game_state.phase,
                            &self.bet_input,
                        );

                        if let Some(command) = cmd {
                            match self.handle_command(command) {
                                Ok(true) => return Ok(()), // Quit
                                Ok(false) => {}
                                Err(e) => {
                                    tracing::warn!("game error: {}", e);
                                    self.game_state.message =
                                        Some(format!("Error: {}", e));
                                }
                            }
                        }
                    }
                }
                TelnetEvent::Resize { width, height } => {
                    self.terminal
                        .resize(ratatui::layout::Rect::new(0, 0, width, height))?;
                }
                TelnetEvent::Command(_) => {
                    // Protocol commands handled inside connection
                }
            }

            self.render().await?;
        }
    }

    /// Handle a game command. Returns `Ok(true)` if the session should end.
    fn handle_command(&mut self, command: GameCommand) -> Result<bool, ServerError> {
        match command {
            GameCommand::Quit => Ok(true),
            GameCommand::BetDigit(c) => {
                if self.bet_input.len() < 6 {
                    self.bet_input.push(c);
                }
                Ok(false)
            }
            GameCommand::BetBackspace => {
                self.bet_input.pop();
                Ok(false)
            }
            GameCommand::BetConfirm => {
                // No valid bet entered yet — ignore
                Ok(false)
            }
            GameCommand::PlaceBet(amount) => {
                if amount < self.config.min_bet || amount > self.config.max_bet {
                    self.game_state.message = Some(format!(
                        "Bet must be between {} and {}.",
                        self.config.min_bet, self.config.max_bet
                    ));
                    self.bet_input.clear();
                    return Ok(false);
                }
                let action = PlayerAction::PlaceBet(amount);
                self.game_state =
                    process_action(self.game_state.clone(), action, &mut self.rng)?;
                self.bet_input.clear();
                Ok(false)
            }
            GameCommand::Hit => {
                self.game_state = process_action(
                    self.game_state.clone(),
                    PlayerAction::Hit,
                    &mut self.rng,
                )?;
                Ok(false)
            }
            GameCommand::Stand => {
                self.game_state = process_action(
                    self.game_state.clone(),
                    PlayerAction::Stand,
                    &mut self.rng,
                )?;
                Ok(false)
            }
            GameCommand::DoubleDown => {
                self.game_state = process_action(
                    self.game_state.clone(),
                    PlayerAction::DoubleDown,
                    &mut self.rng,
                )?;
                Ok(false)
            }
            GameCommand::Split => {
                self.game_state = process_action(
                    self.game_state.clone(),
                    PlayerAction::Split,
                    &mut self.rng,
                )?;
                Ok(false)
            }
            GameCommand::NewRound => {
                self.game_state = process_action(
                    self.game_state.clone(),
                    PlayerAction::NewRound,
                    &mut self.rng,
                )?;
                Ok(false)
            }
        }
    }

    /// Render the current game state and send the output to the client.
    async fn render(&mut self) -> Result<(), ServerError> {
        let bet_input = self.bet_input.clone();
        self.terminal.draw(|frame| {
            render_game(frame, &self.game_state, &bet_input);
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
