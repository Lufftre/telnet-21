use std::fmt;

/// Card suits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Suit {
    Hearts,
    Diamonds,
    Clubs,
    Spades,
}

impl Suit {
    /// Unicode symbol for the suit.
    pub fn symbol(self) -> char {
        match self {
            Suit::Hearts => '♥',
            Suit::Diamonds => '♦',
            Suit::Clubs => '♣',
            Suit::Spades => '♠',
        }
    }
}

impl fmt::Display for Suit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.symbol())
    }
}

/// Card ranks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Rank {
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    Ten,
    Jack,
    Queen,
    King,
    Ace,
}

impl Rank {
    /// Base blackjack value (Ace = 11, face cards = 10).
    pub fn value(self) -> u8 {
        match self {
            Rank::Two => 2,
            Rank::Three => 3,
            Rank::Four => 4,
            Rank::Five => 5,
            Rank::Six => 6,
            Rank::Seven => 7,
            Rank::Eight => 8,
            Rank::Nine => 9,
            Rank::Ten | Rank::Jack | Rank::Queen | Rank::King => 10,
            Rank::Ace => 11,
        }
    }

    /// Short label for display (e.g., "A", "K", "10", "2").
    pub fn label(self) -> &'static str {
        match self {
            Rank::Two => "2",
            Rank::Three => "3",
            Rank::Four => "4",
            Rank::Five => "5",
            Rank::Six => "6",
            Rank::Seven => "7",
            Rank::Eight => "8",
            Rank::Nine => "9",
            Rank::Ten => "10",
            Rank::Jack => "J",
            Rank::Queen => "Q",
            Rank::King => "K",
            Rank::Ace => "A",
        }
    }
}

impl fmt::Display for Rank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label())
    }
}

/// A single playing card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Card {
    pub suit: Suit,
    pub rank: Rank,
}

impl Card {
    pub fn new(suit: Suit, rank: Rank) -> Self {
        Self { suit, rank }
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.rank, self.suit)
    }
}

/// A deck of 52 playing cards.
#[derive(Debug, Clone)]
pub struct Deck {
    cards: Vec<Card>,
}

impl Deck {
    /// All suits in standard order.
    const SUITS: [Suit; 4] = [Suit::Hearts, Suit::Diamonds, Suit::Clubs, Suit::Spades];

    /// All ranks in standard order.
    const RANKS: [Rank; 13] = [
        Rank::Two,
        Rank::Three,
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
        Rank::Ten,
        Rank::Jack,
        Rank::Queen,
        Rank::King,
        Rank::Ace,
    ];

    /// Create a new shuffled 52-card deck.
    pub fn new_shuffled(rng: &mut impl rand::Rng) -> Self {
        use rand::seq::SliceRandom;
        let mut cards: Vec<Card> = Self::SUITS
            .iter()
            .flat_map(|&suit| Self::RANKS.iter().map(move |&rank| Card::new(suit, rank)))
            .collect();
        cards.shuffle(rng);
        Self { cards }
    }

    /// Create a deck from a specific set of cards (for testing).
    /// Cards are drawn from the end, so the first card in the vec is drawn last.
    pub fn from_cards(cards: Vec<Card>) -> Self {
        Self { cards }
    }

    /// Draw the top card from the deck.
    pub fn draw(&mut self) -> Option<Card> {
        self.cards.pop()
    }

    /// Number of cards remaining in the deck.
    pub fn remaining(&self) -> usize {
        self.cards.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rank_values() {
        assert_eq!(Rank::Two.value(), 2);
        assert_eq!(Rank::Three.value(), 3);
        assert_eq!(Rank::Four.value(), 4);
        assert_eq!(Rank::Five.value(), 5);
        assert_eq!(Rank::Six.value(), 6);
        assert_eq!(Rank::Seven.value(), 7);
        assert_eq!(Rank::Eight.value(), 8);
        assert_eq!(Rank::Nine.value(), 9);
        assert_eq!(Rank::Ten.value(), 10);
        assert_eq!(Rank::Jack.value(), 10);
        assert_eq!(Rank::Queen.value(), 10);
        assert_eq!(Rank::King.value(), 10);
        assert_eq!(Rank::Ace.value(), 11);
    }

    #[test]
    fn test_rank_labels() {
        assert_eq!(Rank::Two.label(), "2");
        assert_eq!(Rank::Ten.label(), "10");
        assert_eq!(Rank::Jack.label(), "J");
        assert_eq!(Rank::Queen.label(), "Q");
        assert_eq!(Rank::King.label(), "K");
        assert_eq!(Rank::Ace.label(), "A");
    }

    #[test]
    fn test_suit_symbols() {
        assert_eq!(Suit::Hearts.symbol(), '♥');
        assert_eq!(Suit::Diamonds.symbol(), '♦');
        assert_eq!(Suit::Clubs.symbol(), '♣');
        assert_eq!(Suit::Spades.symbol(), '♠');
    }

    #[test]
    fn test_card_display() {
        let card = Card::new(Suit::Hearts, Rank::Ace);
        assert_eq!(format!("{card}"), "A♥");
        let card = Card::new(Suit::Spades, Rank::Ten);
        assert_eq!(format!("{card}"), "10♠");
    }

    #[test]
    fn test_deck_has_52_cards() {
        let mut rng = rand::rng();
        let deck = Deck::new_shuffled(&mut rng);
        assert_eq!(deck.remaining(), 52);
    }

    #[test]
    fn test_deck_draw_reduces_count() {
        let mut rng = rand::rng();
        let mut deck = Deck::new_shuffled(&mut rng);
        assert_eq!(deck.remaining(), 52);
        let card = deck.draw();
        assert!(card.is_some());
        assert_eq!(deck.remaining(), 51);
    }

    #[test]
    fn test_deck_draw_empty_returns_none() {
        let mut deck = Deck::from_cards(vec![]);
        assert_eq!(deck.draw(), None);
    }

    #[test]
    fn test_deck_from_cards_draws_from_end() {
        let cards = vec![
            Card::new(Suit::Hearts, Rank::Two),
            Card::new(Suit::Spades, Rank::Ace),
        ];
        let mut deck = Deck::from_cards(cards);
        // pop() draws from the end, so Ace of Spades is drawn first
        assert_eq!(deck.draw(), Some(Card::new(Suit::Spades, Rank::Ace)));
        assert_eq!(deck.draw(), Some(Card::new(Suit::Hearts, Rank::Two)));
        assert_eq!(deck.draw(), None);
    }

    #[test]
    fn test_deck_all_unique_cards() {
        let mut rng = rand::rng();
        let mut deck = Deck::new_shuffled(&mut rng);
        let mut seen = std::collections::HashSet::new();
        while let Some(card) = deck.draw() {
            assert!(seen.insert(card), "duplicate card: {card}");
        }
        assert_eq!(seen.len(), 52);
    }
}
