use crate::game::actions::PlayerAction;
use crate::game::state::GamePhase;

/// Errors that can occur during game logic.
#[derive(Debug, thiserror::Error)]
pub enum GameError {
    #[error("invalid action {action:?} during {phase:?}")]
    InvalidAction { action: PlayerAction, phase: GamePhase },
    #[error("insufficient chips: have {have}, need {need}")]
    InsufficientChips { have: u32, need: u32 },
    #[error("bet {0} is outside allowed range")]
    InvalidBet(u32),
    #[error("deck is empty")]
    DeckEmpty,
    #[error("cannot split: hand is not a pair")]
    CannotSplit,
    #[error("not your turn: seat {seat}, active seat is {active}")]
    NotYourTurn { seat: usize, active: usize },
    #[error("table is full (max {max} players)")]
    TableFull { max: usize },
    #[error("invalid seat: {0}")]
    InvalidSeat(usize),
    #[error("seat {0} is not in the current round")]
    NotInRound(usize),
    #[error("seat {0} has already placed a bet")]
    AlreadyBet(usize),
}
