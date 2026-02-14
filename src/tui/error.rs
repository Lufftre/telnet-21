/// Errors from TUI rendering.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("terminal too small: need {min_w}x{min_h}, got {actual_w}x{actual_h}")]
    TerminalTooSmall {
        min_w: u16,
        min_h: u16,
        actual_w: u16,
        actual_h: u16,
    },
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
