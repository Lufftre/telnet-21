/// Telnet protocol constants.
pub const IAC: u8 = 255;
pub const WILL: u8 = 251;
pub const WONT: u8 = 252;
pub const DO: u8 = 253;
pub const DONT: u8 = 254;
pub const SB: u8 = 250;
pub const SE: u8 = 240;

/// Telnet option codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TelnetOption {
    /// Option 1: Echo.
    Echo,
    /// Option 3: Suppress Go-Ahead.
    SuppressGoAhead,
    /// Option 31: Negotiate About Window Size.
    Naws,
    /// Option 34: Linemode.
    Linemode,
    /// Option 39: New Environment Option.
    NewEnviron,
    /// Unknown option.
    Unknown(u8),
}

impl TelnetOption {
    /// Convert a byte to a TelnetOption.
    pub fn from_byte(byte: u8) -> Self {
        match byte {
            1 => TelnetOption::Echo,
            3 => TelnetOption::SuppressGoAhead,
            31 => TelnetOption::Naws,
            34 => TelnetOption::Linemode,
            39 => TelnetOption::NewEnviron,
            other => TelnetOption::Unknown(other),
        }
    }

    /// Convert a TelnetOption to its byte code.
    pub fn to_byte(self) -> u8 {
        match self {
            TelnetOption::Echo => 1,
            TelnetOption::SuppressGoAhead => 3,
            TelnetOption::Naws => 31,
            TelnetOption::Linemode => 34,
            TelnetOption::NewEnviron => 39,
            TelnetOption::Unknown(b) => b,
        }
    }
}

/// A telnet protocol command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelnetCommand {
    Will(TelnetOption),
    Wont(TelnetOption),
    Do(TelnetOption),
    Dont(TelnetOption),
    Subnegotiation(TelnetOption, Vec<u8>),
}
