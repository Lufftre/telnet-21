use crate::protocol::telnet::{self, TelnetCommand, TelnetOption};

/// Events parsed from the telnet byte stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelnetEvent {
    /// Raw data bytes (user input).
    Data(Vec<u8>),
    /// A telnet protocol command.
    Command(TelnetCommand),
    /// Terminal resize notification (from NAWS subnegotiation).
    Resize { width: u16, height: u16 },
}

/// Internal parser state for the telnet codec.
#[derive(Debug, Clone)]
enum ParserState {
    Normal,
    SawIac,
    SawWill,
    SawWont,
    SawDo,
    SawDont,
    InSubnegotiation {
        option: TelnetOption,
        data: Vec<u8>,
        saw_iac: bool,
    },
}

/// Incremental telnet byte stream parser.
#[derive(Debug, Clone)]
pub struct TelnetCodec {
    state: ParserState,
    data_buffer: Vec<u8>,
}

impl TelnetCodec {
    pub fn new() -> Self {
        Self {
            state: ParserState::Normal,
            data_buffer: Vec::new(),
        }
    }

    /// Feed bytes into the parser and return all parsed events.
    pub fn decode(&mut self, bytes: &[u8]) -> Vec<TelnetEvent> {
        let mut events = Vec::new();

        for &byte in bytes {
            match std::mem::replace(&mut self.state, ParserState::Normal) {
                ParserState::Normal => {
                    if byte == telnet::IAC {
                        // Flush any accumulated data
                        if !self.data_buffer.is_empty() {
                            events.push(TelnetEvent::Data(
                                std::mem::take(&mut self.data_buffer),
                            ));
                        }
                        self.state = ParserState::SawIac;
                    } else {
                        self.data_buffer.push(byte);
                    }
                }
                ParserState::SawIac => match byte {
                    telnet::IAC => {
                        // Escaped 0xFF — literal data byte
                        self.data_buffer.push(0xFF);
                    }
                    telnet::WILL => {
                        self.state = ParserState::SawWill;
                    }
                    telnet::WONT => {
                        self.state = ParserState::SawWont;
                    }
                    telnet::DO => {
                        self.state = ParserState::SawDo;
                    }
                    telnet::DONT => {
                        self.state = ParserState::SawDont;
                    }
                    telnet::SB => {
                        self.state = ParserState::InSubnegotiation {
                            option: TelnetOption::Unknown(0),
                            data: Vec::new(),
                            saw_iac: false,
                        };
                    }
                    _ => {
                        // Unknown command byte — ignore
                    }
                },
                ParserState::SawWill => {
                    let option = TelnetOption::from_byte(byte);
                    events.push(TelnetEvent::Command(TelnetCommand::Will(option)));
                }
                ParserState::SawWont => {
                    let option = TelnetOption::from_byte(byte);
                    events.push(TelnetEvent::Command(TelnetCommand::Wont(option)));
                }
                ParserState::SawDo => {
                    let option = TelnetOption::from_byte(byte);
                    events.push(TelnetEvent::Command(TelnetCommand::Do(option)));
                }
                ParserState::SawDont => {
                    let option = TelnetOption::from_byte(byte);
                    events.push(TelnetEvent::Command(TelnetCommand::Dont(option)));
                }
                ParserState::InSubnegotiation {
                    option,
                    mut data,
                    saw_iac,
                } => {
                    if option == TelnetOption::Unknown(0) && data.is_empty() && !saw_iac {
                        // First byte in subnegotiation is the option
                        self.state = ParserState::InSubnegotiation {
                            option: TelnetOption::from_byte(byte),
                            data,
                            saw_iac: false,
                        };
                    } else if saw_iac {
                        if byte == telnet::SE {
                            // End of subnegotiation
                            let event = parse_subnegotiation(option, &data);
                            events.push(event);
                        } else {
                            // IAC in subnegotiation that isn't SE — treat as data
                            data.push(telnet::IAC);
                            data.push(byte);
                            self.state = ParserState::InSubnegotiation {
                                option,
                                data,
                                saw_iac: false,
                            };
                        }
                    } else if byte == telnet::IAC {
                        self.state = ParserState::InSubnegotiation {
                            option,
                            data,
                            saw_iac: true,
                        };
                    } else {
                        data.push(byte);
                        self.state = ParserState::InSubnegotiation {
                            option,
                            data,
                            saw_iac: false,
                        };
                    }
                }
            }
        }

        // Flush any remaining data
        if !self.data_buffer.is_empty() {
            events.push(TelnetEvent::Data(
                std::mem::take(&mut self.data_buffer),
            ));
        }

        events
    }

    /// Encode a telnet command to bytes for sending.
    pub fn encode_command(cmd: &TelnetCommand) -> Vec<u8> {
        match cmd {
            TelnetCommand::Will(opt) => vec![telnet::IAC, telnet::WILL, opt.to_byte()],
            TelnetCommand::Wont(opt) => vec![telnet::IAC, telnet::WONT, opt.to_byte()],
            TelnetCommand::Do(opt) => vec![telnet::IAC, telnet::DO, opt.to_byte()],
            TelnetCommand::Dont(opt) => vec![telnet::IAC, telnet::DONT, opt.to_byte()],
            TelnetCommand::Subnegotiation(opt, data) => {
                let mut bytes = vec![telnet::IAC, telnet::SB, opt.to_byte()];
                bytes.extend_from_slice(data);
                bytes.push(telnet::IAC);
                bytes.push(telnet::SE);
                bytes
            }
        }
    }
}

impl Default for TelnetCodec {
    fn default() -> Self {
        Self::new()
    }
}

/// Parse a completed subnegotiation into a TelnetEvent.
fn parse_subnegotiation(option: TelnetOption, data: &[u8]) -> TelnetEvent {
    if option == TelnetOption::Naws && data.len() == 4 {
        let width = u16::from_be_bytes([data[0], data[1]]);
        let height = u16::from_be_bytes([data[2], data[3]]);
        TelnetEvent::Resize { width, height }
    } else {
        TelnetEvent::Command(TelnetCommand::Subnegotiation(option, data.to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_plain_data() {
        let mut codec = TelnetCodec::new();
        let events = codec.decode(b"hello");
        assert_eq!(events, vec![TelnetEvent::Data(b"hello".to_vec())]);
    }

    #[test]
    fn test_decode_iac_will() {
        let mut codec = TelnetCodec::new();
        let events = codec.decode(&[telnet::IAC, telnet::WILL, 1]); // WILL ECHO
        assert_eq!(
            events,
            vec![TelnetEvent::Command(TelnetCommand::Will(TelnetOption::Echo))]
        );
    }

    #[test]
    fn test_decode_iac_wont() {
        let mut codec = TelnetCodec::new();
        let events = codec.decode(&[telnet::IAC, telnet::WONT, 3]); // WONT SGA
        assert_eq!(
            events,
            vec![TelnetEvent::Command(TelnetCommand::Wont(
                TelnetOption::SuppressGoAhead
            ))]
        );
    }

    #[test]
    fn test_decode_iac_do() {
        let mut codec = TelnetCodec::new();
        let events = codec.decode(&[telnet::IAC, telnet::DO, 31]); // DO NAWS
        assert_eq!(
            events,
            vec![TelnetEvent::Command(TelnetCommand::Do(TelnetOption::Naws))]
        );
    }

    #[test]
    fn test_decode_iac_dont() {
        let mut codec = TelnetCodec::new();
        let events = codec.decode(&[telnet::IAC, telnet::DONT, 1]); // DONT ECHO
        assert_eq!(
            events,
            vec![TelnetEvent::Command(TelnetCommand::Dont(
                TelnetOption::Echo
            ))]
        );
    }

    #[test]
    fn test_decode_double_iac() {
        let mut codec = TelnetCodec::new();
        let events = codec.decode(&[telnet::IAC, telnet::IAC]);
        assert_eq!(events, vec![TelnetEvent::Data(vec![0xFF])]);
    }

    #[test]
    fn test_decode_naws_subnegotiation() {
        let mut codec = TelnetCodec::new();
        // IAC SB NAWS 0x00 0x50 0x00 0x18 IAC SE → 80x24
        let bytes = [
            telnet::IAC,
            telnet::SB,
            31, // NAWS
            0x00,
            0x50, // width = 80
            0x00,
            0x18, // height = 24
            telnet::IAC,
            telnet::SE,
        ];
        let events = codec.decode(&bytes);
        assert_eq!(
            events,
            vec![TelnetEvent::Resize {
                width: 80,
                height: 24
            }]
        );
    }

    #[test]
    fn test_decode_mixed_data_and_commands() {
        let mut codec = TelnetCodec::new();
        let mut bytes = b"hi".to_vec();
        bytes.extend_from_slice(&[telnet::IAC, telnet::WILL, 1]);
        bytes.extend_from_slice(b"bye");

        let events = codec.decode(&bytes);
        assert_eq!(
            events,
            vec![
                TelnetEvent::Data(b"hi".to_vec()),
                TelnetEvent::Command(TelnetCommand::Will(TelnetOption::Echo)),
                TelnetEvent::Data(b"bye".to_vec()),
            ]
        );
    }

    #[test]
    fn test_decode_incremental() {
        let mut codec = TelnetCodec::new();

        // Feed IAC in one call, WILL ECHO in the next
        let events1 = codec.decode(&[telnet::IAC]);
        assert!(events1.is_empty());

        let events2 = codec.decode(&[telnet::WILL, 1]);
        assert_eq!(
            events2,
            vec![TelnetEvent::Command(TelnetCommand::Will(TelnetOption::Echo))]
        );
    }

    #[test]
    fn test_encode_will() {
        let bytes = TelnetCodec::encode_command(&TelnetCommand::Will(TelnetOption::Echo));
        assert_eq!(bytes, vec![telnet::IAC, telnet::WILL, 1]);
    }

    #[test]
    fn test_encode_subnegotiation() {
        let bytes = TelnetCodec::encode_command(&TelnetCommand::Subnegotiation(
            TelnetOption::Naws,
            vec![0x00, 0x50, 0x00, 0x18],
        ));
        assert_eq!(
            bytes,
            vec![
                telnet::IAC,
                telnet::SB,
                31,
                0x00,
                0x50,
                0x00,
                0x18,
                telnet::IAC,
                telnet::SE,
            ]
        );
    }
}
