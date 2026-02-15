use crate::game::error::GameError;
use crate::protocol::error::ProtocolError;
use crate::tui::error::RenderError;

/// Errors from the server/session layer.
#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    #[error("connection error: {0}")]
    Connection(#[from] ProtocolError),
    #[error("game error: {0}")]
    Game(#[from] GameError),
    #[error("render error: {0}")]
    Render(#[from] RenderError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("client disconnected")]
    Disconnected,
    #[error("table is full")]
    TableFull,
}
