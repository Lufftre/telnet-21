use crate::server::error::ServerError;

/// Top-level application error.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("server error: {0}")]
    Server(#[from] ServerError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
