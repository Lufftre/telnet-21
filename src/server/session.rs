use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use tokio::net::TcpStream;
use tokio::sync::{oneshot, watch};
use tokio::time::MissedTickBehavior;

use crate::common::config::ServerConfig;
use crate::game::table::{SeatId, TableState};
use crate::protocol::codec::TelnetEvent;
use crate::server::connection::Connection;
use crate::server::error::ServerError;
use crate::server::table_actor::{TableCommand, TableHandle};
use crate::server::terminal::{SharedBuffer, TerminalWriter};
use crate::tui::input::{map_to_table_command, parse_key, InputResult};
use crate::tui::render::{render_betting_modal, render_table};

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
        addr: SocketAddr,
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

        // Resolve player name: USER env var → reverse DNS → "Anon"
        let name = match connection.user_name() {
            Some(user) => user.to_string(),
            None => resolve_player_name(addr).await,
        };

        // Request a seat at the table
        let (respond_tx, respond_rx) = oneshot::channel();
        table_handle
            .send(TableCommand::Join {
                name,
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

        let mut anim_interval = tokio::time::interval(Duration::from_millis(33));
        anim_interval.set_missed_tick_behavior(MissedTickBehavior::Skip);

        loop {
            let animating = self.table_handle.current_state().is_animating();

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
                // Animation tick — re-render at ~30fps during deal animation
                _ = anim_interval.tick(), if animating => {
                    self.render().await?;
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
        let min_bet = self.config.min_bet;
        let max_bet = self.config.max_bet;

        self.terminal.draw(|frame| {
            render_table(frame, &state, seat_id, &bet_input);

            // Betting modal overlay when player hasn't placed their bet
            let show_modal = matches!(state.phase, crate::game::table::TablePhase::Betting)
                && state.seats[seat_id]
                    .as_ref()
                    .is_some_and(|s| !s.has_bet);
            if show_modal {
                let chips = state.seats[seat_id]
                    .as_ref()
                    .map(|s| s.chips)
                    .unwrap_or(0);
                render_betting_modal(frame, frame.area(), chips, &bet_input, min_bet, max_bet);
            }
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

/// Resolve a player name from a socket address via reverse DNS.
/// Falls back to "Anon" if the lookup fails or times out.
async fn resolve_player_name(addr: SocketAddr) -> String {
    use tokio::time::{timeout, Duration};

    let ip = addr.ip();
    let result = timeout(Duration::from_secs(2), tokio::task::spawn_blocking(move || {
        use std::net::ToSocketAddrs;
        // Reverse DNS: look up the hostname for this IP
        let sock = (ip, 0u16);
        match sock.to_socket_addrs() {
            Ok(_) => {
                // to_socket_addrs doesn't do reverse DNS; use dns_lookup or libc
                // Fall back to the dns-lookup crate style: getnameinfo
                dns_reverse_lookup(ip)
            }
            Err(_) => None,
        }
    }))
    .await;

    match result {
        Ok(Ok(Some(name))) => name,
        _ => "Anon".to_string(),
    }
}

/// Perform a reverse DNS lookup using libc getnameinfo.
fn dns_reverse_lookup(ip: std::net::IpAddr) -> Option<String> {
    use std::ffi::CStr;

    let (addr, addr_len): (*const libc::sockaddr, libc::socklen_t) = match ip {
        std::net::IpAddr::V4(v4) => {
            let octets = v4.octets();
            let sa = libc::sockaddr_in {
                sin_len: std::mem::size_of::<libc::sockaddr_in>() as u8,
                sin_family: libc::AF_INET as u8,
                sin_port: 0,
                sin_addr: libc::in_addr {
                    s_addr: u32::from_ne_bytes(octets),
                },
                sin_zero: [0; 8],
            };
            let ptr = Box::into_raw(Box::new(sa));
            (ptr.cast(), std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t)
        }
        std::net::IpAddr::V6(v6) => {
            let octets = v6.octets();
            let mut sa: libc::sockaddr_in6 = unsafe { std::mem::zeroed() };
            sa.sin6_len = std::mem::size_of::<libc::sockaddr_in6>() as u8;
            sa.sin6_family = libc::AF_INET6 as u8;
            sa.sin6_addr = libc::in6_addr { s6_addr: octets };
            let ptr = Box::into_raw(Box::new(sa));
            (ptr.cast(), std::mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t)
        }
    };

    let mut host_buf = [0u8; 256];
    let ret = unsafe {
        libc::getnameinfo(
            addr,
            addr_len,
            host_buf.as_mut_ptr().cast(),
            host_buf.len() as libc::socklen_t,
            std::ptr::null_mut(),
            0,
            0, // NI_NAMEREQD not set — returns IP string on failure
        )
    };

    // Free the allocated sockaddr
    unsafe {
        match ip {
            std::net::IpAddr::V4(_) => {
                let _ = Box::from_raw(addr as *mut libc::sockaddr_in);
            }
            std::net::IpAddr::V6(_) => {
                let _ = Box::from_raw(addr as *mut libc::sockaddr_in6);
            }
        }
    }

    if ret != 0 {
        return None;
    }

    let hostname = unsafe { CStr::from_ptr(host_buf.as_ptr().cast()) }
        .to_str()
        .ok()?
        .to_string();

    // If getnameinfo just returned the IP string, treat as no hostname
    if hostname == ip.to_string() {
        return None;
    }

    // Strip domain suffix for cleaner display (e.g. "luddes-macbook.local" → "luddes-macbook")
    let short = hostname.split('.').next().unwrap_or(&hostname);
    Some(short.to_string())
}
