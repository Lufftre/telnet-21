use crate::game::card::Card;

/// Width of a single card in characters.
pub const CARD_WIDTH: usize = 7;
/// Height of a single card in lines.
pub const CARD_HEIGHT: usize = 5;
/// Horizontal overlap offset when displaying multiple cards.
pub const CARD_OVERLAP: usize = 4;

/// Generate ASCII art lines for a card.
///
/// Each card is 7 chars wide × 5 lines tall.
/// ```text
/// ┌─────┐
/// │ A   │
/// │  ♠  │
/// │   A │
/// └─────┘
/// ```
pub fn card_art(card: &Card, face_up: bool) -> Vec<String> {
    if !face_up {
        return vec![
            "┌─────┐".to_string(),
            "│░░░░░│".to_string(),
            "│░░░░░│".to_string(),
            "│░░░░░│".to_string(),
            "└─────┘".to_string(),
        ];
    }

    let rank = card.rank.label();
    let suit = card.suit.symbol();

    // Pad rank label for alignment (10 is 2 chars, others are 1)
    let (top_rank, bot_rank) = if rank.len() == 2 {
        (format!("{rank}  "), format!("  {rank}"))
    } else {
        (format!(" {rank}   "), format!("   {rank} "))
    };

    vec![
        "┌─────┐".to_string(),
        format!("│{top_rank}│"),
        format!("│  {suit}  │"),
        format!("│{bot_rank}│"),
        "└─────┘".to_string(),
    ]
}

/// Render multiple cards side-by-side with overlap into a list of display lines.
pub fn render_hand_cards(cards: &[Card], face_down_indices: &[usize]) -> Vec<String> {
    if cards.is_empty() {
        return vec![String::new(); CARD_HEIGHT];
    }

    let card_arts: Vec<Vec<String>> = cards
        .iter()
        .enumerate()
        .map(|(i, card)| {
            let face_up = !face_down_indices.contains(&i);
            card_art(card, face_up)
        })
        .collect();

    let mut lines = vec![String::new(); CARD_HEIGHT];

    for (card_idx, art) in card_arts.iter().enumerate() {
        for (line_idx, line) in art.iter().enumerate() {
            if card_idx == 0 {
                lines[line_idx].push_str(line);
            } else {
                // Overlap: only append the rightmost portion
                let overlap_chars: usize = CARD_WIDTH - CARD_OVERLAP;
                if line.chars().count() > overlap_chars {
                    let suffix: String = line.chars().skip(overlap_chars).collect();
                    lines[line_idx].push_str(&suffix);
                }
            }
        }
    }

    lines
}
