use crate::game::hand::Hand;

/// State of a single hand being played (a player can have multiple after splitting).
#[derive(Debug, Clone)]
pub struct HandState {
    /// The cards in this hand.
    pub hand: Hand,
    /// The bet placed on this hand.
    pub bet: u32,
    /// Whether the player has stood on this hand.
    pub stood: bool,
    /// Whether the player doubled down on this hand.
    pub doubled: bool,
}

impl HandState {
    pub fn new(bet: u32) -> Self {
        Self {
            hand: Hand::new(),
            bet,
            stood: false,
            doubled: false,
        }
    }
}

/// A player's overall state across a round.
#[derive(Debug, Clone)]
pub struct PlayerState {
    /// Current chip count (before bets for current round are placed).
    pub chips: u32,
    /// The player's hand(s) in the current round.
    pub hands: Vec<HandState>,
    /// Index of the hand currently being acted on.
    pub active_hand: usize,
}

impl PlayerState {
    /// Create a new player with the given starting chips and no hands.
    pub fn new(starting_chips: u32) -> Self {
        Self {
            chips: starting_chips,
            hands: Vec::new(),
            active_hand: 0,
        }
    }

    /// Get a reference to the currently active hand, if any.
    pub fn active_hand(&self) -> Option<&HandState> {
        self.hands.get(self.active_hand)
    }

    /// Get a mutable reference to the currently active hand, if any.
    pub fn active_hand_mut(&mut self) -> Option<&mut HandState> {
        self.hands.get_mut(self.active_hand)
    }

    /// True if all hands are either stood, busted, or doubled.
    pub fn all_hands_resolved(&self) -> bool {
        self.hands.iter().all(|h| h.stood || h.hand.is_bust() || h.doubled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::card::{Card, Rank, Suit};

    fn card(rank: Rank) -> Card {
        Card::new(Suit::Spades, rank)
    }

    fn hand_state_with(ranks: &[Rank], bet: u32, stood: bool) -> HandState {
        let mut hand = Hand::new();
        for &r in ranks {
            hand.push(card(r));
        }
        HandState {
            hand,
            bet,
            stood,
            doubled: false,
        }
    }

    #[test]
    fn test_player_state_new() {
        let p = PlayerState::new(1000);
        assert_eq!(p.chips, 1000);
        assert!(p.hands.is_empty());
        assert_eq!(p.active_hand, 0);
    }

    #[test]
    fn test_active_hand_returns_correct_hand() {
        let mut p = PlayerState::new(1000);
        p.hands.push(hand_state_with(&[Rank::Five, Rank::Six], 100, false));
        p.hands.push(hand_state_with(&[Rank::Eight, Rank::Nine], 100, false));
        p.active_hand = 1;
        let h = p.active_hand().unwrap();
        assert_eq!(h.hand.cards()[0].rank, Rank::Eight);
    }

    #[test]
    fn test_active_hand_out_of_bounds_returns_none() {
        let p = PlayerState::new(1000);
        assert!(p.active_hand().is_none());
    }

    #[test]
    fn test_all_hands_resolved_all_stood() {
        let mut p = PlayerState::new(1000);
        p.hands.push(hand_state_with(&[Rank::King, Rank::Seven], 100, true));
        p.hands.push(hand_state_with(&[Rank::Nine, Rank::Eight], 100, true));
        assert!(p.all_hands_resolved());
    }

    #[test]
    fn test_all_hands_resolved_mixed() {
        let mut p = PlayerState::new(1000);
        p.hands.push(hand_state_with(&[Rank::King, Rank::Seven], 100, true));
        p.hands.push(hand_state_with(&[Rank::Nine, Rank::Eight], 100, false));
        assert!(!p.all_hands_resolved());
    }

    #[test]
    fn test_all_hands_resolved_bust_counts() {
        let mut p = PlayerState::new(1000);
        // K+Q+5 = 25 = bust
        p.hands.push(hand_state_with(
            &[Rank::King, Rank::Queen, Rank::Five],
            100,
            false,
        ));
        assert!(p.all_hands_resolved());
    }
}
