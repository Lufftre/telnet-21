use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;

use crate::protocol::codec::{TelnetCodec, TelnetEvent};
use crate::protocol::error::ProtocolError;
use crate::protocol::negotiate::Negotiator;

/// Read buffer size for TCP reads.
const READ_BUF_SIZE: usize = 4096;

/// Wraps a `TcpStream` with telnet protocol handling.
///
/// Provides an async interface for reading telnet events and writing
/// raw bytes to the client.
pub struct Connection {
    reader: OwnedReadHalf,
    writer: OwnedWriteHalf,
    codec: TelnetCodec,
    negotiator: Negotiator,
}

impl Connection {
    /// Create a new connection from a TCP stream.
    pub fn new(stream: TcpStream) -> Self {
        let (reader, writer) = stream.into_split();
        Self {
            reader,
            writer,
            codec: TelnetCodec::new(),
            negotiator: Negotiator::new(),
        }
    }

    /// Perform initial telnet negotiation.
    ///
    /// Sends WILL ECHO, WILL SGA, DO NAWS and waits briefly for responses.
    pub async fn negotiate(&mut self) -> Result<(), ProtocolError> {
        let init_bytes = Negotiator::initial_negotiation();
        self.writer.write_all(&init_bytes).await?;

        // Read negotiation responses in a loop with a timeout.
        // Multiple reads may be needed for multi-step negotiations like NEW-ENVIRON.
        let mut buf = [0u8; READ_BUF_SIZE];
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(2);

        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                break;
            }

            match tokio::time::timeout(remaining, self.reader.read(&mut buf)).await {
                Ok(Ok(0)) => {
                    return Err(ProtocolError::NegotiationFailed(
                        "client disconnected".into(),
                    ))
                }
                Ok(Ok(n)) => {
                    let events = self.codec.decode(&buf[..n]);
                    for event in events {
                        match event {
                            TelnetEvent::Command(cmd) => {
                                if let Some(response) = self.negotiator.handle_command(&cmd) {
                                    self.writer.write_all(&response).await?;
                                }
                            }
                            TelnetEvent::Resize { width, height } => {
                                self.negotiator.set_terminal_size(width, height);
                            }
                            TelnetEvent::Data(_) => {
                                // Ignore data during negotiation
                            }
                        }
                    }

                    // If we have the basics, give a short grace period for
                    // optional negotiations (NEW-ENVIRON) then move on.
                    if self.negotiator.is_ready() {
                        let grace = std::time::Duration::from_millis(200);
                        let grace_deadline = tokio::time::Instant::now() + grace;
                        let effective = deadline.min(grace_deadline);
                        while tokio::time::Instant::now() < effective {
                            let left =
                                effective.saturating_duration_since(tokio::time::Instant::now());
                            if left.is_zero() {
                                break;
                            }
                            match tokio::time::timeout(left, self.reader.read(&mut buf)).await {
                                Ok(Ok(0)) => break,
                                Ok(Ok(n)) => {
                                    let events = self.codec.decode(&buf[..n]);
                                    for event in events {
                                        match event {
                                            TelnetEvent::Command(cmd) => {
                                                if let Some(response) =
                                                    self.negotiator.handle_command(&cmd)
                                                {
                                                    self.writer.write_all(&response).await?;
                                                }
                                            }
                                            TelnetEvent::Resize { width, height } => {
                                                self.negotiator
                                                    .set_terminal_size(width, height);
                                            }
                                            TelnetEvent::Data(_) => {}
                                        }
                                    }
                                }
                                _ => break,
                            }
                        }
                        break;
                    }
                }
                Ok(Err(e)) => return Err(ProtocolError::Io(e)),
                Err(_) => {
                    tracing::warn!("telnet negotiation timed out, proceeding with defaults");
                    break;
                }
            }
        }

        Ok(())
    }

    /// Read the next telnet event, blocking until data is available.
    pub async fn read_event(&mut self) -> Result<TelnetEvent, ProtocolError> {
        let mut buf = [0u8; READ_BUF_SIZE];

        loop {
            let n = self.reader.read(&mut buf).await?;
            if n == 0 {
                return Err(ProtocolError::Io(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "client disconnected",
                )));
            }

            let events = self.codec.decode(&buf[..n]);
            for event in events {
                match &event {
                    TelnetEvent::Command(cmd) => {
                        if let Some(response) = self.negotiator.handle_command(cmd) {
                            self.writer.write_all(&response).await?;
                        }
                        // If it's not a resize or data, keep reading
                    }
                    TelnetEvent::Resize { width, height } => {
                        self.negotiator.set_terminal_size(*width, *height);
                        return Ok(event);
                    }
                    TelnetEvent::Data(_) => {
                        return Ok(event);
                    }
                }
            }
        }
    }

    /// Write raw bytes to the client connection.
    pub async fn write_all(&mut self, data: &[u8]) -> Result<(), std::io::Error> {
        self.writer.write_all(data).await?;
        self.writer.flush().await?;
        Ok(())
    }

    /// Get the negotiated terminal size.
    pub fn terminal_size(&self) -> (u16, u16) {
        self.negotiator.terminal_size()
    }

    /// Get the USER environment variable from the client, if available.
    pub fn user_name(&self) -> Option<&str> {
        self.negotiator.user_name()
    }
}
