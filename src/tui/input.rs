use crate::game::state::GamePhase;
use crate::game::table::{SeatId, TableAction, TablePhase, TableState};

/// Parsed key events from raw telnet data bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyEvent {
    Char(char),
    Enter,
    Backspace,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Unknown,
}

/// Game commands derived from key events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameCommand {
    PlaceBet(u32),
    Hit,
    Stand,
    DoubleDown,
    Split,
    NewRound,
    Quit,
    BetDigit(char),
    BetBackspace,
    BetConfirm,
}

/// Parse raw data bytes into key events.
///
/// Handles single ASCII bytes and common escape sequences for arrow keys.
pub fn parse_key(bytes: &[u8]) -> Vec<KeyEvent> {
    let mut events = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let byte = bytes[i];

        if byte == 0x1b {
            // Escape sequence
            if i + 2 < bytes.len() && bytes[i + 1] == b'[' {
                let key = match bytes[i + 2] {
                    b'A' => KeyEvent::Up,
                    b'B' => KeyEvent::Down,
                    b'C' => KeyEvent::Right,
                    b'D' => KeyEvent::Left,
                    _ => KeyEvent::Unknown,
                };
                events.push(key);
                i += 3;
            } else {
                events.push(KeyEvent::Escape);
                i += 1;
            }
        } else {
            let key = match byte {
                b'\r' | b'\n' => KeyEvent::Enter,
                0x7f | 0x08 => KeyEvent::Backspace,
                0x03 => KeyEvent::Escape, // Ctrl+C treated as escape
                b if b.is_ascii_graphic() || b == b' ' => KeyEvent::Char(b as char),
                _ => KeyEvent::Unknown,
            };
            events.push(key);
            i += 1;
        }
    }

    events
}

/// Map a key event to a game command based on the current game phase.
pub fn map_to_command(key: &KeyEvent, phase: &GamePhase, bet_input: &str) -> Option<GameCommand> {
    // 'q' always quits regardless of phase
    if let KeyEvent::Char('q') = key {
        return Some(GameCommand::Quit);
    }

    match phase {
        GamePhase::Betting => match key {
            KeyEvent::Char(c) if c.is_ascii_digit() => Some(GameCommand::BetDigit(*c)),
            KeyEvent::Backspace => Some(GameCommand::BetBackspace),
            KeyEvent::Enter => {
                if let Ok(amount) = bet_input.parse::<u32>()
                    && amount > 0
                {
                    return Some(GameCommand::PlaceBet(amount));
                }
                Some(GameCommand::BetConfirm)
            }
            _ => None,
        },
        GamePhase::PlayerTurn => match key {
            KeyEvent::Char('h') => Some(GameCommand::Hit),
            KeyEvent::Char('s') => Some(GameCommand::Stand),
            KeyEvent::Char('d') => Some(GameCommand::DoubleDown),
            KeyEvent::Char('p') => Some(GameCommand::Split),
            _ => None,
        },
        GamePhase::Resolution => match key {
            KeyEvent::Enter | KeyEvent::Char(' ') => Some(GameCommand::NewRound),
            _ => None,
        },
        // No player input during dealing or dealer turn
        GamePhase::Dealing | GamePhase::DealerTurn => None,
    }
}

// ── Multiplayer input mapping ────────────────────────────────────────────────

/// Result of mapping a key event in multiplayer context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputResult {
    /// Player wants to quit.
    Quit,
    /// A digit for bet input.
    BetDigit(char),
    /// Delete last bet digit.
    BetBackspace,
    /// A game action at the table.
    TableAction(TableAction),
}

/// Map a key event to a table command based on the multiplayer table state.
///
/// Only processes game keys if it is this player's turn.
/// Only processes bet input if this player hasn't bet yet.
pub fn map_to_table_command(
    key: &KeyEvent,
    table: &TableState,
    my_seat: SeatId,
    bet_input: &str,
) -> Option<InputResult> {
    if let KeyEvent::Char('q') = key {
        return Some(InputResult::Quit);
    }

    match &table.phase {
        TablePhase::Betting => {
            let my_state = table.seats[my_seat].as_ref()?;
            if my_state.has_bet {
                return None;
            }
            match key {
                KeyEvent::Char(c) if c.is_ascii_digit() => Some(InputResult::BetDigit(*c)),
                KeyEvent::Backspace => Some(InputResult::BetBackspace),
                KeyEvent::Enter => {
                    if let Ok(amount) = bet_input.parse::<u32>()
                        && amount > 0
                    {
                        return Some(InputResult::TableAction(TableAction::PlaceBet(
                            amount,
                        )));
                    }
                    None
                }
                _ => None,
            }
        }
        TablePhase::PlayerTurn { active_seat } => {
            if *active_seat != my_seat {
                return None;
            }
            match key {
                KeyEvent::Char('h') => Some(InputResult::TableAction(TableAction::Hit)),
                KeyEvent::Char('s') => Some(InputResult::TableAction(TableAction::Stand)),
                KeyEvent::Char('d') => Some(InputResult::TableAction(TableAction::DoubleDown)),
                KeyEvent::Char('p') => Some(InputResult::TableAction(TableAction::Split)),
                _ => None,
            }
        }
        TablePhase::Resolution => match key {
            KeyEvent::Enter | KeyEvent::Char(' ') => {
                Some(InputResult::TableAction(TableAction::ReadyForNextRound))
            }
            _ => None,
        },
        TablePhase::WaitingForPlayers | TablePhase::Dealing | TablePhase::DealerTurn => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // -- parse_key --

    #[test]
    fn test_parse_ascii_char() {
        assert_eq!(parse_key(b"h"), vec![KeyEvent::Char('h')]);
    }

    #[test]
    fn test_parse_enter_cr() {
        assert_eq!(parse_key(&[0x0D]), vec![KeyEvent::Enter]);
    }

    #[test]
    fn test_parse_enter_lf() {
        assert_eq!(parse_key(&[0x0A]), vec![KeyEvent::Enter]);
    }

    #[test]
    fn test_parse_backspace() {
        assert_eq!(parse_key(&[0x7F]), vec![KeyEvent::Backspace]);
    }

    #[test]
    fn test_parse_backspace_0x08() {
        assert_eq!(parse_key(&[0x08]), vec![KeyEvent::Backspace]);
    }

    #[test]
    fn test_parse_ctrl_c() {
        assert_eq!(parse_key(&[0x03]), vec![KeyEvent::Escape]);
    }

    #[test]
    fn test_parse_arrow_up() {
        assert_eq!(parse_key(&[0x1b, b'[', b'A']), vec![KeyEvent::Up]);
    }

    #[test]
    fn test_parse_arrow_down() {
        assert_eq!(parse_key(&[0x1b, b'[', b'B']), vec![KeyEvent::Down]);
    }

    #[test]
    fn test_parse_arrow_right() {
        assert_eq!(parse_key(&[0x1b, b'[', b'C']), vec![KeyEvent::Right]);
    }

    #[test]
    fn test_parse_arrow_left() {
        assert_eq!(parse_key(&[0x1b, b'[', b'D']), vec![KeyEvent::Left]);
    }

    #[test]
    fn test_parse_escape_alone() {
        assert_eq!(parse_key(&[0x1b]), vec![KeyEvent::Escape]);
    }

    #[test]
    fn test_parse_multiple_bytes() {
        let events = parse_key(b"hs");
        assert_eq!(events, vec![KeyEvent::Char('h'), KeyEvent::Char('s')]);
    }

    #[test]
    fn test_parse_space() {
        assert_eq!(parse_key(b" "), vec![KeyEvent::Char(' ')]);
    }

    // -- map_to_command --

    #[test]
    fn test_map_q_always_quits() {
        let q = KeyEvent::Char('q');
        assert_eq!(
            map_to_command(&q, &GamePhase::Betting, ""),
            Some(GameCommand::Quit)
        );
        assert_eq!(
            map_to_command(&q, &GamePhase::PlayerTurn, ""),
            Some(GameCommand::Quit)
        );
        assert_eq!(
            map_to_command(&q, &GamePhase::Resolution, ""),
            Some(GameCommand::Quit)
        );
    }

    #[test]
    fn test_map_hit_in_player_turn() {
        assert_eq!(
            map_to_command(&KeyEvent::Char('h'), &GamePhase::PlayerTurn, ""),
            Some(GameCommand::Hit)
        );
    }

    #[test]
    fn test_map_stand_in_player_turn() {
        assert_eq!(
            map_to_command(&KeyEvent::Char('s'), &GamePhase::PlayerTurn, ""),
            Some(GameCommand::Stand)
        );
    }

    #[test]
    fn test_map_double_in_player_turn() {
        assert_eq!(
            map_to_command(&KeyEvent::Char('d'), &GamePhase::PlayerTurn, ""),
            Some(GameCommand::DoubleDown)
        );
    }

    #[test]
    fn test_map_split_in_player_turn() {
        assert_eq!(
            map_to_command(&KeyEvent::Char('p'), &GamePhase::PlayerTurn, ""),
            Some(GameCommand::Split)
        );
    }

    #[test]
    fn test_map_enter_in_resolution() {
        assert_eq!(
            map_to_command(&KeyEvent::Enter, &GamePhase::Resolution, ""),
            Some(GameCommand::NewRound)
        );
    }

    #[test]
    fn test_map_space_in_resolution() {
        assert_eq!(
            map_to_command(&KeyEvent::Char(' '), &GamePhase::Resolution, ""),
            Some(GameCommand::NewRound)
        );
    }

    #[test]
    fn test_map_digit_in_betting() {
        assert_eq!(
            map_to_command(&KeyEvent::Char('5'), &GamePhase::Betting, ""),
            Some(GameCommand::BetDigit('5'))
        );
    }

    #[test]
    fn test_map_enter_in_betting_with_valid_amount() {
        assert_eq!(
            map_to_command(&KeyEvent::Enter, &GamePhase::Betting, "100"),
            Some(GameCommand::PlaceBet(100))
        );
    }

    #[test]
    fn test_map_enter_in_betting_with_empty_input() {
        assert_eq!(
            map_to_command(&KeyEvent::Enter, &GamePhase::Betting, ""),
            Some(GameCommand::BetConfirm)
        );
    }

    #[test]
    fn test_map_backspace_in_betting() {
        assert_eq!(
            map_to_command(&KeyEvent::Backspace, &GamePhase::Betting, "10"),
            Some(GameCommand::BetBackspace)
        );
    }

    #[test]
    fn test_map_no_input_during_dealing() {
        assert_eq!(
            map_to_command(&KeyEvent::Char('h'), &GamePhase::Dealing, ""),
            None
        );
    }

    #[test]
    fn test_map_no_input_during_dealer_turn() {
        assert_eq!(
            map_to_command(&KeyEvent::Char('h'), &GamePhase::DealerTurn, ""),
            None
        );
    }
}
