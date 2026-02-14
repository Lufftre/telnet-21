/// Errors from telnet protocol handling.
#[derive(Debug, thiserror::Error)]
pub enum ProtocolError {
    #[error("malformed telnet sequence")]
    MalformedSequence,
    #[error("negotiation failed: {0}")]
    NegotiationFailed(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
