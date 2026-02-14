use crate::game::card::Deck;
use crate::game::hand::Hand;
use crate::game::player::PlayerState;

/// The current phase of a blackjack round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GamePhase {
    /// Waiting for the player to place a bet.
    Betting,
    /// Cards are being dealt (transient phase).
    Dealing,
    /// Player's turn — choosing actions on their hand(s).
    PlayerTurn,
    /// Dealer reveals hole card and draws to 17+.
    DealerTurn,
    /// Round is over, showing results.
    Resolution,
}

/// The outcome of a single hand in a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundResult {
    /// Player wins, 1:1 payout.
    Win,
    /// Natural blackjack, 3:2 payout.
    Blackjack,
    /// Dealer wins.
    Lose,
    /// Tie — bet returned.
    Push,
    /// Player busted — loses bet.
    Bust,
}

/// The complete state of a blackjack game for one player.
#[derive(Debug, Clone)]
pub struct GameState {
    /// Current phase of the round.
    pub phase: GamePhase,
    /// Player's state (chips, hands, bets).
    pub player: PlayerState,
    /// Dealer's hand.
    pub dealer_hand: Hand,
    /// The deck being played from.
    pub deck: Deck,
    /// Results for each player hand after resolution.
    pub results: Vec<RoundResult>,
    /// Status message to display in the TUI.
    pub message: Option<String>,
}

impl GameState {
    /// Create a new game in the Betting phase with a fresh shuffled deck.
    pub fn new(starting_chips: u32, rng: &mut impl rand::Rng) -> Self {
        Self {
            phase: GamePhase::Betting,
            player: PlayerState::new(starting_chips),
            dealer_hand: Hand::new(),
            deck: Deck::new_shuffled(rng),
            results: Vec::new(),
            message: Some("Place your bet to begin!".to_string()),
        }
    }
}
