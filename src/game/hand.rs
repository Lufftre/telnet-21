use crate::game::card::{Card, Rank};

/// The computed value of a hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandValue {
    /// Best non-bust value.
    Value(u8),
    /// Total exceeds 21 regardless of ace counting.
    Bust,
}

impl HandValue {
    /// Returns the numeric value if not bust.
    pub fn as_u8(self) -> Option<u8> {
        match self {
            HandValue::Value(v) => Some(v),
            HandValue::Bust => None,
        }
    }
}

/// A hand of cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hand {
    cards: Vec<Card>,
}

impl Hand {
    pub fn new() -> Self {
        Self { cards: Vec::new() }
    }

    /// Add a card to the hand.
    pub fn push(&mut self, card: Card) {
        self.cards.push(card);
    }

    /// View the cards in the hand.
    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    /// Calculate the best hand value.
    ///
    /// All aces start at 11. If the total exceeds 21, aces are reduced to 1
    /// one at a time until the total is 21 or less, or all aces are reduced.
    pub fn value(&self) -> HandValue {
        let mut total: u16 = 0;
        let mut aces: u8 = 0;

        for card in &self.cards {
            total += card.rank.value() as u16;
            if card.rank == Rank::Ace {
                aces += 1;
            }
        }

        while total > 21 && aces > 0 {
            total -= 10;
            aces -= 1;
        }

        if total > 21 {
            HandValue::Bust
        } else {
            HandValue::Value(total as u8)
        }
    }

    /// True if this is a natural blackjack (exactly 2 cards totaling 21).
    pub fn is_blackjack(&self) -> bool {
        self.cards.len() == 2 && self.value() == HandValue::Value(21)
    }

    /// True if the hand has busted (value > 21).
    pub fn is_bust(&self) -> bool {
        self.value() == HandValue::Bust
    }

    /// True if the hand has at least one ace currently counted as 11.
    pub fn is_soft(&self) -> bool {
        let mut total: u16 = 0;
        let mut aces: u8 = 0;

        for card in &self.cards {
            total += card.rank.value() as u16;
            if card.rank == Rank::Ace {
                aces += 1;
            }
        }

        while total > 21 && aces > 0 {
            total -= 10;
            aces -= 1;
        }

        // If there are still aces counted as 11, the hand is soft
        total <= 21 && aces > 0
    }

    /// True if the hand is a pair (exactly 2 cards of the same rank).
    pub fn can_split(&self) -> bool {
        self.cards.len() == 2 && self.cards[0].rank == self.cards[1].rank
    }

    /// Number of cards in the hand.
    pub fn len(&self) -> usize {
        self.cards.len()
    }

    /// True if the hand has no cards.
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }
}

impl Default for Hand {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::card::{Card, Rank, Suit};

    fn card(rank: Rank) -> Card {
        Card::new(Suit::Spades, rank)
    }

    fn hand_of(ranks: &[Rank]) -> Hand {
        let mut h = Hand::new();
        for &r in ranks {
            h.push(card(r));
        }
        h
    }

    // -- Hand::value --

    #[test]
    fn test_hand_value_simple_numbers() {
        let h = hand_of(&[Rank::Five, Rank::Seven]);
        assert_eq!(h.value(), HandValue::Value(12));
    }

    #[test]
    fn test_hand_value_face_cards_are_ten() {
        let h = hand_of(&[Rank::King, Rank::Queen]);
        assert_eq!(h.value(), HandValue::Value(20));
    }

    #[test]
    fn test_hand_value_ace_as_eleven() {
        let h = hand_of(&[Rank::Ace, Rank::Five]);
        assert_eq!(h.value(), HandValue::Value(16));
    }

    #[test]
    fn test_hand_value_ace_reduced_to_one() {
        let h = hand_of(&[Rank::Ace, Rank::Nine, Rank::Five]);
        assert_eq!(h.value(), HandValue::Value(15));
    }

    #[test]
    fn test_hand_value_two_aces() {
        let h = hand_of(&[Rank::Ace, Rank::Ace]);
        assert_eq!(h.value(), HandValue::Value(12));
    }

    #[test]
    fn test_hand_value_three_aces() {
        let h = hand_of(&[Rank::Ace, Rank::Ace, Rank::Ace]);
        assert_eq!(h.value(), HandValue::Value(13));
    }

    #[test]
    fn test_hand_value_bust() {
        let h = hand_of(&[Rank::King, Rank::Queen, Rank::Five]);
        assert_eq!(h.value(), HandValue::Bust);
    }

    #[test]
    fn test_hand_value_empty_hand() {
        let h = Hand::new();
        assert_eq!(h.value(), HandValue::Value(0));
    }

    // -- Hand::is_blackjack --

    #[test]
    fn test_blackjack_ace_king() {
        let h = hand_of(&[Rank::Ace, Rank::King]);
        assert!(h.is_blackjack());
    }

    #[test]
    fn test_blackjack_ace_ten() {
        let h = hand_of(&[Rank::Ace, Rank::Ten]);
        assert!(h.is_blackjack());
    }

    #[test]
    fn test_not_blackjack_three_cards_21() {
        let h = hand_of(&[Rank::Seven, Rank::Seven, Rank::Seven]);
        assert_eq!(h.value(), HandValue::Value(21));
        assert!(!h.is_blackjack());
    }

    #[test]
    fn test_not_blackjack_two_cards_not_21() {
        let h = hand_of(&[Rank::Five, Rank::Six]);
        assert!(!h.is_blackjack());
    }

    // -- Hand::is_bust --

    #[test]
    fn test_bust_over_21() {
        let h = hand_of(&[Rank::King, Rank::Queen, Rank::Five]);
        assert!(h.is_bust());
    }

    #[test]
    fn test_not_bust_21() {
        let h = hand_of(&[Rank::King, Rank::Ace]);
        assert!(!h.is_bust());
    }

    #[test]
    fn test_not_bust_under_21() {
        let h = hand_of(&[Rank::Eight, Rank::Five]);
        assert!(!h.is_bust());
    }

    // -- Hand::is_soft --

    #[test]
    fn test_soft_ace_seven() {
        let h = hand_of(&[Rank::Ace, Rank::Seven]);
        assert!(h.is_soft());
    }

    #[test]
    fn test_not_soft_ace_demoted() {
        let h = hand_of(&[Rank::Ace, Rank::Nine, Rank::Five]);
        assert!(!h.is_soft());
    }

    #[test]
    fn test_not_soft_no_ace() {
        let h = hand_of(&[Rank::King, Rank::Seven]);
        assert!(!h.is_soft());
    }

    #[test]
    fn test_soft_two_aces() {
        // A+A = 12 (one ace at 11, one at 1) — still soft
        let h = hand_of(&[Rank::Ace, Rank::Ace]);
        assert!(h.is_soft());
    }

    // -- Hand::can_split --

    #[test]
    fn test_can_split_pair() {
        let h = hand_of(&[Rank::Eight, Rank::Eight]);
        assert!(h.can_split());
    }

    #[test]
    fn test_cannot_split_different_ranks() {
        let h = hand_of(&[Rank::Eight, Rank::Nine]);
        assert!(!h.can_split());
    }

    #[test]
    fn test_cannot_split_three_cards() {
        let h = hand_of(&[Rank::Five, Rank::Five, Rank::Five]);
        assert!(!h.can_split());
    }

    // -- HandValue::as_u8 --

    #[test]
    fn test_hand_value_as_u8() {
        assert_eq!(HandValue::Value(17).as_u8(), Some(17));
        assert_eq!(HandValue::Bust.as_u8(), None);
    }

    // -- Hand::len / is_empty --

    #[test]
    fn test_hand_len_and_empty() {
        let mut h = Hand::new();
        assert!(h.is_empty());
        assert_eq!(h.len(), 0);
        h.push(card(Rank::Five));
        assert!(!h.is_empty());
        assert_eq!(h.len(), 1);
    }
}
