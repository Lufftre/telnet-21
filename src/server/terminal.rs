use std::io::{self, Write};
use std::sync::{Arc, Mutex};

/// Shared buffer for extracting rendered output from the terminal backend.
#[derive(Debug, Clone)]
pub struct SharedBuffer {
    inner: Arc<Mutex<Vec<u8>>>,
}

impl SharedBuffer {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Vec::with_capacity(4096))),
        }
    }

    /// Take the buffered bytes, replacing them with an empty buffer.
    pub fn take(&self) -> Vec<u8> {
        let mut buf = self.inner.lock().expect("buffer lock poisoned");
        std::mem::take(&mut *buf)
    }
}

impl Default for SharedBuffer {
    fn default() -> Self {
        Self::new()
    }
}

/// A `Write` adapter that buffers output for later async transmission.
///
/// Used as the backing writer for `CrosstermBackend` so that ratatui
/// renders to a buffer instead of directly to a file descriptor.
/// After `terminal.draw()`, the session extracts the buffer via the
/// shared `SharedBuffer` handle and sends it over the TCP connection.
#[derive(Debug, Clone)]
pub struct TerminalWriter {
    buffer: SharedBuffer,
}

impl TerminalWriter {
    pub fn new(buffer: SharedBuffer) -> Self {
        Self { buffer }
    }
}

impl Write for TerminalWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut inner = self.buffer.inner.lock().expect("buffer lock poisoned");
        inner.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
