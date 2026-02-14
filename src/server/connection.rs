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

        // Read negotiation responses with a timeout
        let mut buf = [0u8; READ_BUF_SIZE];
        match tokio::time::timeout(
            std::time::Duration::from_secs(2),
            self.reader.read(&mut buf),
        )
        .await
        {
            Ok(Ok(0)) => return Err(ProtocolError::NegotiationFailed("client disconnected".into())),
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
            }
            Ok(Err(e)) => return Err(ProtocolError::Io(e)),
            Err(_) => {
                // Timeout — proceed without all options agreed
                tracing::warn!("telnet negotiation timed out, proceeding with defaults");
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
}
