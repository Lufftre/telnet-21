use crate::protocol::codec::TelnetCodec;
use crate::protocol::telnet::{TelnetCommand, TelnetOption};

/// Default terminal size when NAWS is not available.
const DEFAULT_WIDTH: u16 = 80;
const DEFAULT_HEIGHT: u16 = 24;

/// Telnet option negotiation state machine.
#[derive(Debug)]
pub struct Negotiator {
    echo_agreed: bool,
    sga_agreed: bool,
    naws_agreed: bool,
    terminal_size: Option<(u16, u16)>,
}

impl Negotiator {
    pub fn new() -> Self {
        Self {
            echo_agreed: false,
            sga_agreed: false,
            naws_agreed: false,
            terminal_size: None,
        }
    }

    /// Returns the initial negotiation bytes to send to the client.
    ///
    /// Requests: WILL ECHO, WILL SGA, DO NAWS
    pub fn initial_negotiation() -> Vec<u8> {
        let mut bytes = Vec::new();
        // Server will echo (client should not local echo)
        bytes.extend_from_slice(&TelnetCodec::encode_command(
            &TelnetCommand::Will(TelnetOption::Echo),
        ));
        // Suppress go-ahead (full-duplex)
        bytes.extend_from_slice(&TelnetCodec::encode_command(
            &TelnetCommand::Will(TelnetOption::SuppressGoAhead),
        ));
        // Request client to send window size
        bytes.extend_from_slice(&TelnetCodec::encode_command(
            &TelnetCommand::Do(TelnetOption::Naws),
        ));
        bytes
    }

    /// Process an incoming telnet command and return optional response bytes.
    pub fn handle_command(&mut self, cmd: &TelnetCommand) -> Option<Vec<u8>> {
        match cmd {
            TelnetCommand::Do(TelnetOption::Echo) => {
                self.echo_agreed = true;
                None
            }
            TelnetCommand::Do(TelnetOption::SuppressGoAhead) => {
                self.sga_agreed = true;
                None
            }
            TelnetCommand::Will(TelnetOption::Naws) => {
                self.naws_agreed = true;
                None // Client will send NAWS subnegotiation next
            }
            TelnetCommand::Wont(TelnetOption::Naws) => {
                self.naws_agreed = false;
                None
            }
            TelnetCommand::Dont(TelnetOption::Echo) => {
                self.echo_agreed = false;
                None
            }
            TelnetCommand::Dont(TelnetOption::SuppressGoAhead) => {
                self.sga_agreed = false;
                None
            }
            // Reject any WILL from client that we don't support
            TelnetCommand::Will(opt) => {
                Some(TelnetCodec::encode_command(&TelnetCommand::Dont(*opt)))
            }
            // Acknowledge any WONT
            TelnetCommand::Wont(_) => None,
            // Reject any DO from client (we only WILL what we initiated)
            TelnetCommand::Do(opt) => {
                Some(TelnetCodec::encode_command(&TelnetCommand::Wont(*opt)))
            }
            TelnetCommand::Dont(_) => None,
            TelnetCommand::Subnegotiation(_, _) => None,
        }
    }

    /// Set the terminal size (called when NAWS data is received).
    pub fn set_terminal_size(&mut self, width: u16, height: u16) {
        self.terminal_size = Some((width, height));
    }

    /// Get the negotiated terminal size, or default 80x24.
    pub fn terminal_size(&self) -> (u16, u16) {
        self.terminal_size.unwrap_or((DEFAULT_WIDTH, DEFAULT_HEIGHT))
    }

    /// True if echo and SGA are agreed upon (minimum for TUI mode).
    pub fn is_ready(&self) -> bool {
        self.echo_agreed && self.sga_agreed
    }
}

impl Default for Negotiator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::telnet;

    #[test]
    fn test_initial_negotiation_bytes() {
        let bytes = Negotiator::initial_negotiation();
        // Should contain: WILL ECHO, WILL SGA, DO NAWS
        assert!(bytes.windows(3).any(|w| w == [telnet::IAC, telnet::WILL, 1])); // ECHO
        assert!(bytes.windows(3).any(|w| w == [telnet::IAC, telnet::WILL, 3])); // SGA
        assert!(bytes.windows(3).any(|w| w == [telnet::IAC, telnet::DO, 31])); // NAWS
        assert_eq!(bytes.len(), 9); // 3 commands × 3 bytes
    }

    #[test]
    fn test_handle_do_echo_agrees() {
        let mut neg = Negotiator::new();
        assert!(!neg.echo_agreed);
        let response = neg.handle_command(&TelnetCommand::Do(TelnetOption::Echo));
        assert!(neg.echo_agreed);
        assert!(response.is_none());
    }

    #[test]
    fn test_handle_do_sga_agrees() {
        let mut neg = Negotiator::new();
        assert!(!neg.sga_agreed);
        let response = neg.handle_command(&TelnetCommand::Do(TelnetOption::SuppressGoAhead));
        assert!(neg.sga_agreed);
        assert!(response.is_none());
    }

    #[test]
    fn test_handle_will_naws_agrees() {
        let mut neg = Negotiator::new();
        let response = neg.handle_command(&TelnetCommand::Will(TelnetOption::Naws));
        assert!(neg.naws_agreed);
        assert!(response.is_none());
    }

    #[test]
    fn test_handle_wont_naws_disagrees() {
        let mut neg = Negotiator::new();
        neg.naws_agreed = true;
        let response = neg.handle_command(&TelnetCommand::Wont(TelnetOption::Naws));
        assert!(!neg.naws_agreed);
        assert!(response.is_none());
    }

    #[test]
    fn test_handle_unsupported_will_responds_dont() {
        let mut neg = Negotiator::new();
        let response = neg
            .handle_command(&TelnetCommand::Will(TelnetOption::Linemode))
            .unwrap();
        assert_eq!(response, vec![telnet::IAC, telnet::DONT, 34]); // DONT LINEMODE
    }

    #[test]
    fn test_handle_unsupported_do_responds_wont() {
        let mut neg = Negotiator::new();
        let response = neg
            .handle_command(&TelnetCommand::Do(TelnetOption::Linemode))
            .unwrap();
        assert_eq!(response, vec![telnet::IAC, telnet::WONT, 34]); // WONT LINEMODE
    }

    #[test]
    fn test_is_ready_requires_echo_and_sga() {
        let mut neg = Negotiator::new();
        assert!(!neg.is_ready());

        neg.handle_command(&TelnetCommand::Do(TelnetOption::Echo));
        assert!(!neg.is_ready()); // only echo

        neg.handle_command(&TelnetCommand::Do(TelnetOption::SuppressGoAhead));
        assert!(neg.is_ready()); // both
    }

    #[test]
    fn test_terminal_size_default() {
        let neg = Negotiator::new();
        assert_eq!(neg.terminal_size(), (80, 24));
    }

    #[test]
    fn test_terminal_size_after_set() {
        let mut neg = Negotiator::new();
        neg.set_terminal_size(120, 40);
        assert_eq!(neg.terminal_size(), (120, 40));
    }
}
