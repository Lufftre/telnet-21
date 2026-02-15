use std::time::Duration;

use crate::game::card::{Card, Rank, Suit};
use crate::tui::framebuffer::{Color, PixelBuffer};

/// Card dimensions in pixels.
pub const CARD_W: i32 = 13;
pub const CARD_H: i32 = 18;
/// Horizontal pixel overlap between adjacent cards.
pub const CARD_OVERLAP: i32 = 5;

const RADIUS: i32 = 2;
pub const SHADOW_OFFSET: i32 = 2;

/// Total duration of the dealing animation.
pub const DEAL_ANIM_DURATION: Duration = Duration::from_millis(500);
/// Duration for a single card to slide in.
pub const DEAL_CARD_SLIDE: Duration = Duration::from_millis(120);
/// Duration of the dealer hole card flip animation.
pub const FLIP_ANIM_DURATION: Duration = Duration::from_millis(250);
const SHADOW_ALPHA: u8 = 70;

const CARD_FACE: Color = Color::new(250, 245, 238);
const CARD_EDGE_HI: Color = Color::new(255, 253, 250);
const CARD_EDGE_LO: Color = Color::new(215, 210, 200);
const SHADOW_COLOR: Color = Color::new(8, 12, 10);
const CARD_BACK: Color = Color::new(30, 80, 160);
const CARD_BACK_INNER: Color = Color::new(45, 100, 190);

// ── Pixel font: 3 wide × 5 tall ─────────────────────────────────────────────

const GLYPH_W: i32 = 3;
const GLYPH_H: i32 = 5;

fn glyph(c: char) -> [u8; 5] {
    match c {
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        '2' => [0b110, 0b001, 0b010, 0b100, 0b111],
        '3' => [0b110, 0b001, 0b010, 0b001, 0b110],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b110, 0b001, 0b110],
        '6' => [0b010, 0b100, 0b111, 0b101, 0b010],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b010, 0b101, 0b010, 0b101, 0b010],
        '9' => [0b010, 0b101, 0b111, 0b001, 0b010],
        '0' => [0b010, 0b101, 0b101, 0b101, 0b010],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b010],
        'J' => [0b011, 0b001, 0b001, 0b101, 0b010],
        'Q' => [0b010, 0b101, 0b101, 0b010, 0b001],
        'K' => [0b101, 0b110, 0b100, 0b110, 0b101],
        _ => [0; 5],
    }
}

fn draw_glyph(fb: &mut PixelBuffer, x: i32, y: i32, c: char, color: Color) {
    let g = glyph(c);
    for (row, &bits) in g.iter().enumerate() {
        for col in 0..GLYPH_W {
            if bits & (1 << (GLYPH_W - 1 - col)) != 0 {
                fb.set(x + col, y + row as i32, color);
            }
        }
    }
}

fn draw_glyph_flipped(fb: &mut PixelBuffer, x: i32, y: i32, c: char, color: Color) {
    let g = glyph(c);
    for (row, &bits) in g.iter().enumerate() {
        for col in 0..GLYPH_W {
            if bits & (1 << (GLYPH_W - 1 - col)) != 0 {
                fb.set(
                    x + GLYPH_W - 1 - col,
                    y + GLYPH_H - 1 - row as i32,
                    color,
                );
            }
        }
    }
}

fn rank_chars(rank: Rank) -> &'static [char] {
    match rank {
        Rank::Ace => &['A'],
        Rank::Two => &['2'],
        Rank::Three => &['3'],
        Rank::Four => &['4'],
        Rank::Five => &['5'],
        Rank::Six => &['6'],
        Rank::Seven => &['7'],
        Rank::Eight => &['8'],
        Rank::Nine => &['9'],
        Rank::Ten => &['1', '0'],
        Rank::Jack => &['J'],
        Rank::Queen => &['Q'],
        Rank::King => &['K'],
    }
}

fn rank_width(rank: Rank) -> i32 {
    let n = rank_chars(rank).len() as i32;
    n * GLYPH_W + (n - 1) // 1px gap between multi-char ranks
}

fn draw_rank(fb: &mut PixelBuffer, x: i32, y: i32, rank: Rank, color: Color) {
    let chars = rank_chars(rank);
    let mut cx = x;
    for &c in chars {
        draw_glyph(fb, cx, y, c, color);
        cx += GLYPH_W + 1;
    }
}

fn draw_rank_flipped(fb: &mut PixelBuffer, x: i32, y: i32, rank: Rank, color: Color) {
    let chars = rank_chars(rank);
    let mut cx = x;
    for &c in chars.iter().rev() {
        draw_glyph_flipped(fb, cx, y, c, color);
        cx += GLYPH_W + 1;
    }
}

// ── Suit bitmaps: 7 wide × 6 tall ───────────────────────────────────────────

const HEART_MD: [u16; 6] = [
    0b0110110,
    0b1111111,
    0b1111111,
    0b0111110,
    0b0011100,
    0b0001000,
];

const DIAMOND_MD: [u16; 6] = [
    0b0001000,
    0b0011100,
    0b0111110,
    0b0111110,
    0b0011100,
    0b0001000,
];

const SPADE_MD: [u16; 6] = [
    0b0001000,
    0b0011100,
    0b0111110,
    0b1111111,
    0b0001000,
    0b0011100,
];

const CLUB_MD: [u16; 6] = [
    0b0011100,
    0b0011100,
    0b1011101,
    0b1111111,
    0b0001000,
    0b0011100,
];

const SUIT_BMP_W: u8 = 7;

fn suit_bitmap(suit: Suit) -> &'static [u16] {
    match suit {
        Suit::Hearts => &HEART_MD,
        Suit::Diamonds => &DIAMOND_MD,
        Suit::Spades => &SPADE_MD,
        Suit::Clubs => &CLUB_MD,
    }
}

/// Color for a card suit: red for hearts/diamonds, dark for clubs/spades.
fn suit_color(suit: Suit) -> Color {
    match suit {
        Suit::Hearts | Suit::Diamonds => Color::new(215, 45, 42),
        Suit::Clubs | Suit::Spades => Color::new(35, 35, 55),
    }
}

// ── Card drawing ─────────────────────────────────────────────────────────────

/// Draw a face-up card at pixel coordinates (x, y).
pub fn draw_card_face(fb: &mut PixelBuffer, x: i32, y: i32, card: &Card) {
    // Shadow
    fb.draw_rounded_rect_alpha(
        x + SHADOW_OFFSET,
        y + SHADOW_OFFSET,
        CARD_W,
        CARD_H,
        RADIUS,
        SHADOW_COLOR,
        SHADOW_ALPHA,
    );

    // Card body
    fb.draw_rounded_rect(x, y, CARD_W, CARD_H, RADIUS, CARD_FACE);

    // Embossed edges — highlight top and left
    for i in (RADIUS - 1)..(CARD_W - RADIUS + 1) {
        fb.set(x + i, y + 1, CARD_EDGE_HI);
    }
    for i in (RADIUS - 1)..(CARD_H - RADIUS + 1) {
        fb.set(x + 1, y + i, CARD_EDGE_HI);
    }
    // Shadow bottom and right
    for i in (RADIUS - 1)..(CARD_W - RADIUS + 1) {
        fb.set(x + i, y + CARD_H - 2, CARD_EDGE_LO);
    }
    for i in (RADIUS - 1)..(CARD_H - RADIUS + 1) {
        fb.set(x + CARD_W - 2, y + i, CARD_EDGE_LO);
    }

    let sc = suit_color(card.suit);

    // Top-left rank
    draw_rank(fb, x + 2, y + 2, card.rank, sc);

    // Center suit symbol (7 wide × 6 tall)
    let cx = x + (CARD_W - SUIT_BMP_W as i32) / 2;
    let cy = y + (CARD_H - 6) / 2;
    fb.draw_bitmap(cx, cy, suit_bitmap(card.suit), SUIT_BMP_W, sc);

    // Bottom-right rank (flipped 180°)
    let rw = rank_width(card.rank);
    draw_rank_flipped(fb, x + CARD_W - 2 - rw, y + CARD_H - 2 - GLYPH_H, card.rank, sc);
}

/// Draw a face-down card at pixel coordinates (x, y).
pub fn draw_card_back(fb: &mut PixelBuffer, x: i32, y: i32) {
    // Shadow
    fb.draw_rounded_rect_alpha(
        x + SHADOW_OFFSET,
        y + SHADOW_OFFSET,
        CARD_W,
        CARD_H,
        RADIUS,
        SHADOW_COLOR,
        SHADOW_ALPHA,
    );

    // Card body
    fb.draw_rounded_rect(x, y, CARD_W, CARD_H, RADIUS, CARD_BACK);

    // Inner border pattern
    fb.draw_rounded_rect(x + 2, y + 2, CARD_W - 4, CARD_H - 4, 1, CARD_BACK_INNER);
}

/// Calculate pixel buffer dimensions for a hand of `n` cards with overlap.
pub fn hand_pixel_size(n: usize) -> (usize, usize) {
    if n == 0 {
        return (0, 0);
    }
    let w = CARD_W + (n as i32 - 1) * (CARD_W - CARD_OVERLAP) + SHADOW_OFFSET;
    let h = CARD_H + SHADOW_OFFSET;
    (w as usize, h as usize)
}

/// Draw a card mid-flip at the given progress (0.0 = card back, 1.0 = card face).
///
/// The effect is a horizontal squeeze: the card narrows to zero width at the
/// midpoint (progress = 0.5), then widens again. Before the midpoint it shows
/// the card back; after, the card face.
pub fn draw_card_flip(
    fb: &mut PixelBuffer,
    x: i32,
    y: i32,
    card: &Card,
    progress: f32,
) {
    let progress = progress.clamp(0.0, 1.0);

    // Scale factor: 1.0 at edges, 0.0 at midpoint
    let scale = if progress < 0.5 {
        1.0 - progress * 2.0
    } else {
        (progress - 0.5) * 2.0
    };

    let visible_w = ((CARD_W as f32) * scale).round() as i32;
    if visible_w <= 0 {
        return;
    }

    let x_offset = (CARD_W - visible_w) / 2;

    // Draw full card into a temporary buffer
    let full_w = (CARD_W + SHADOW_OFFSET) as usize;
    let full_h = (CARD_H + SHADOW_OFFSET) as usize;
    let mut temp = PixelBuffer::new(full_w, full_h);

    if progress < 0.5 {
        draw_card_back(&mut temp, 0, 0);
    } else {
        draw_card_face(&mut temp, 0, 0, card);
    }

    // Horizontally squeeze: sample source columns into the narrower width
    for dst_col in 0..visible_w {
        let src_col = ((dst_col as f32 / scale).round() as i32).min(CARD_W + SHADOW_OFFSET - 1);
        for row in 0..full_h as i32 {
            let color = temp.get(src_col as usize, row as usize);
            if !color.is_transparent() {
                fb.set(x + x_offset + dst_col, y + row, color);
            }
        }
    }
}

/// Draw a hand of cards into a pixel buffer.
///
/// Cards are drawn left-to-right with `CARD_OVERLAP` pixel overlap.
/// Indices in `face_down_indices` are rendered face-down.
/// Optional `y_offsets` shifts each card vertically (for deal animation).
/// Optional `flip_card` is `(card_index, progress)` for a flip animation.
pub fn draw_hand(
    fb: &mut PixelBuffer,
    cards: &[Card],
    face_down_indices: &[usize],
    y_offsets: Option<&[i32]>,
    flip_card: Option<(usize, f32)>,
) {
    for (i, card) in cards.iter().enumerate() {
        let x = i as i32 * (CARD_W - CARD_OVERLAP);
        let y = y_offsets.map_or(0, |o| o.get(i).copied().unwrap_or(0));
        if y <= -(CARD_H + SHADOW_OFFSET) {
            continue; // Fully clipped above viewport
        }
        if let Some((flip_idx, progress)) = flip_card
            && i == flip_idx
        {
            draw_card_flip(fb, x, y, card, progress);
            continue;
        }
        if face_down_indices.contains(&i) {
            draw_card_back(fb, x, y);
        } else {
            draw_card_face(fb, x, y, card);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_pixels(fb: &PixelBuffer, color_match: impl Fn(Color) -> bool) -> usize {
        let mut count = 0;
        for y in 0..fb.height() {
            for x in 0..fb.width() {
                if color_match(fb.get(x, y)) {
                    count += 1;
                }
            }
        }
        count
    }

    fn has_any_pixel(fb: &PixelBuffer, color_match: impl Fn(Color) -> bool) -> bool {
        count_pixels(fb, color_match) > 0
    }

    // ── Glyph tests ──────────────────────────────────────────────────────────

    #[test]
    fn test_glyph_exists_for_all_ranks() {
        let rank_chars = ['A', '2', '3', '4', '5', '6', '7', '8', '9', '0', '1', 'J', 'Q', 'K'];
        for ch in rank_chars {
            let g = glyph(ch);
            let has_bits = g.iter().any(|&row| row != 0);
            assert!(has_bits, "glyph for '{ch}' should have non-zero data");
        }
    }

    #[test]
    fn test_glyph_unknown_char_is_empty() {
        let g = glyph('Z');
        assert!(g.iter().all(|&row| row == 0));
    }

    #[test]
    fn test_draw_glyph_writes_pixels() {
        let mut fb = PixelBuffer::new(10, 10);
        let c = Color::new(255, 0, 0);
        draw_glyph(&mut fb, 0, 0, 'A', c);
        assert!(has_any_pixel(&fb, |p| p == c));
    }

    #[test]
    fn test_draw_glyph_flipped_writes_pixels() {
        let mut fb = PixelBuffer::new(10, 10);
        let c = Color::new(0, 255, 0);
        draw_glyph_flipped(&mut fb, 0, 0, 'K', c);
        assert!(has_any_pixel(&fb, |p| p == c));
    }

    // ── Rank tests ───────────────────────────────────────────────────────────

    #[test]
    fn test_rank_chars_single_for_most_ranks() {
        assert_eq!(rank_chars(Rank::Ace), &['A']);
        assert_eq!(rank_chars(Rank::King), &['K']);
        assert_eq!(rank_chars(Rank::Five), &['5']);
    }

    #[test]
    fn test_rank_chars_ten_is_two_chars() {
        assert_eq!(rank_chars(Rank::Ten), &['1', '0']);
    }

    #[test]
    fn test_rank_width_single_char() {
        // Single char rank: 3 pixels wide (GLYPH_W)
        assert_eq!(rank_width(Rank::Ace), GLYPH_W);
    }

    #[test]
    fn test_rank_width_ten_is_wider() {
        // Two chars: 3 + 1 (gap) + 3 = 7
        assert_eq!(rank_width(Rank::Ten), GLYPH_W * 2 + 1);
    }

    // ── Suit color tests ─────────────────────────────────────────────────────

    #[test]
    fn test_suit_color_red_for_hearts_diamonds() {
        let hearts = suit_color(Suit::Hearts);
        let diamonds = suit_color(Suit::Diamonds);
        assert_eq!(hearts, diamonds);
        assert!(hearts.r > hearts.b, "red suits should have more red than blue");
    }

    #[test]
    fn test_suit_color_dark_for_spades_clubs() {
        let spades = suit_color(Suit::Spades);
        let clubs = suit_color(Suit::Clubs);
        assert_eq!(spades, clubs);
        assert!(spades.r < 100, "black suits should be dark");
    }

    // ── Card face drawing tests ──────────────────────────────────────────────

    #[test]
    fn test_draw_card_face_fills_card_body() {
        let (w, h) = ((CARD_W + SHADOW_OFFSET) as usize, (CARD_H + SHADOW_OFFSET) as usize);
        let mut fb = PixelBuffer::new(w, h);
        let card = Card::new(Suit::Hearts, Rank::Ace);
        draw_card_face(&mut fb, 0, 0, &card);
        // Card body uses CARD_FACE color
        assert!(has_any_pixel(&fb, |p| p == CARD_FACE));
    }

    #[test]
    fn test_draw_card_face_has_shadow() {
        let (w, h) = ((CARD_W + SHADOW_OFFSET + 2) as usize, (CARD_H + SHADOW_OFFSET + 2) as usize);
        let mut fb = PixelBuffer::new(w, h);
        let card = Card::new(Suit::Spades, Rank::King);
        draw_card_face(&mut fb, 0, 0, &card);
        // Shadow is drawn with alpha blending — pixels at shadow offset should be non-transparent
        // and different from the card face
        let non_transparent = count_pixels(&fb, |p| !p.is_transparent());
        let face_pixels = count_pixels(&fb, |p| p == CARD_FACE);
        assert!(non_transparent > face_pixels, "shadow should add extra non-transparent pixels");
    }

    #[test]
    fn test_draw_card_face_has_embossed_edges() {
        let (w, h) = ((CARD_W + SHADOW_OFFSET) as usize, (CARD_H + SHADOW_OFFSET) as usize);
        let mut fb = PixelBuffer::new(w, h);
        let card = Card::new(Suit::Diamonds, Rank::Queen);
        draw_card_face(&mut fb, 0, 0, &card);
        assert!(has_any_pixel(&fb, |p| p == CARD_EDGE_HI), "should have highlight edge");
        assert!(has_any_pixel(&fb, |p| p == CARD_EDGE_LO), "should have shadow edge");
    }

    #[test]
    fn test_draw_card_face_has_suit_color_pixels() {
        let (w, h) = ((CARD_W + SHADOW_OFFSET) as usize, (CARD_H + SHADOW_OFFSET) as usize);
        let mut fb = PixelBuffer::new(w, h);
        let card = Card::new(Suit::Hearts, Rank::Ace);
        let sc = suit_color(Suit::Hearts);
        draw_card_face(&mut fb, 0, 0, &card);
        assert!(has_any_pixel(&fb, |p| p == sc), "card face should have suit-colored pixels");
    }

    // ── Card back drawing tests ──────────────────────────────────────────────

    #[test]
    fn test_draw_card_back_uses_back_color() {
        let (w, h) = ((CARD_W + SHADOW_OFFSET) as usize, (CARD_H + SHADOW_OFFSET) as usize);
        let mut fb = PixelBuffer::new(w, h);
        draw_card_back(&mut fb, 0, 0);
        assert!(has_any_pixel(&fb, |p| p == CARD_BACK));
        assert!(has_any_pixel(&fb, |p| p == CARD_BACK_INNER));
    }

    #[test]
    fn test_draw_card_back_differs_from_face() {
        let size = ((CARD_W + SHADOW_OFFSET) as usize, (CARD_H + SHADOW_OFFSET) as usize);
        let mut fb_face = PixelBuffer::new(size.0, size.1);
        let mut fb_back = PixelBuffer::new(size.0, size.1);
        let card = Card::new(Suit::Spades, Rank::Ace);
        draw_card_face(&mut fb_face, 0, 0, &card);
        draw_card_back(&mut fb_back, 0, 0);
        // Face has CARD_FACE pixels, back does not
        assert!(!has_any_pixel(&fb_back, |p| p == CARD_FACE));
    }

    // ── Hand pixel size tests ────────────────────────────────────────────────

    #[test]
    fn test_hand_pixel_size_zero_cards() {
        assert_eq!(hand_pixel_size(0), (0, 0));
    }

    #[test]
    fn test_hand_pixel_size_single_card() {
        let (w, h) = hand_pixel_size(1);
        assert_eq!(w, (CARD_W + SHADOW_OFFSET) as usize);
        assert_eq!(h, (CARD_H + SHADOW_OFFSET) as usize);
    }

    #[test]
    fn test_hand_pixel_size_two_cards_wider_than_one() {
        let (w1, _) = hand_pixel_size(1);
        let (w2, _) = hand_pixel_size(2);
        assert!(w2 > w1, "two cards should be wider than one");
    }

    #[test]
    fn test_hand_pixel_size_height_constant() {
        let (_, h1) = hand_pixel_size(1);
        let (_, h5) = hand_pixel_size(5);
        assert_eq!(h1, h5, "height should not change with card count");
    }

    #[test]
    fn test_hand_pixel_size_overlap_formula() {
        // w = CARD_W + (n-1) * (CARD_W - CARD_OVERLAP) + SHADOW_OFFSET
        let n = 3;
        let expected_w = CARD_W + (n - 1) * (CARD_W - CARD_OVERLAP) + SHADOW_OFFSET;
        let (w, _) = hand_pixel_size(n as usize);
        assert_eq!(w, expected_w as usize);
    }

    // ── Hand drawing tests ───────────────────────────────────────────────────

    #[test]
    fn test_draw_hand_single_card_face_up() {
        let cards = [Card::new(Suit::Hearts, Rank::Ace)];
        let (w, h) = hand_pixel_size(1);
        let mut fb = PixelBuffer::new(w, h);
        draw_hand(&mut fb, &cards, &[], None, None);
        assert!(has_any_pixel(&fb, |p| p == CARD_FACE));
    }

    #[test]
    fn test_draw_hand_face_down_card() {
        let cards = [Card::new(Suit::Hearts, Rank::Ace)];
        let (w, h) = hand_pixel_size(1);
        let mut fb = PixelBuffer::new(w, h);
        draw_hand(&mut fb, &cards, &[0], None, None);
        // Should have back colors, not face color
        assert!(has_any_pixel(&fb, |p| p == CARD_BACK));
        assert!(!has_any_pixel(&fb, |p| p == CARD_FACE));
    }

    #[test]
    fn test_draw_hand_multiple_cards_with_overlap() {
        let cards = [
            Card::new(Suit::Hearts, Rank::Ace),
            Card::new(Suit::Spades, Rank::King),
        ];
        let (w, h) = hand_pixel_size(2);
        let mut fb = PixelBuffer::new(w, h);
        draw_hand(&mut fb, &cards, &[], None, None);
        let non_transparent = count_pixels(&fb, |p| !p.is_transparent());
        assert!(non_transparent > 0);
        // The second card starts at x = CARD_W - CARD_OVERLAP
        // Check there are pixels in the second card region
        let second_card_x = (CARD_W - CARD_OVERLAP) as usize;
        let has_second_card = (second_card_x..w)
            .any(|x| (0..h).any(|y| !fb.get(x, y).is_transparent()));
        assert!(has_second_card, "second card region should have pixels");
    }

    #[test]
    fn test_draw_hand_mixed_face_up_and_down() {
        let cards = [
            Card::new(Suit::Hearts, Rank::Ace),
            Card::new(Suit::Spades, Rank::King),
        ];
        let (w, h) = hand_pixel_size(2);
        let mut fb = PixelBuffer::new(w, h);
        draw_hand(&mut fb, &cards, &[1], None, None); // second card face-down
        // Should have both face and back colors
        assert!(has_any_pixel(&fb, |p| p == CARD_FACE));
        assert!(has_any_pixel(&fb, |p| p == CARD_BACK));
    }

    // ── Y-offset animation tests ─────────────────────────────────────────────

    #[test]
    fn test_draw_hand_y_offsets_none_renders_normally() {
        let cards = [Card::new(Suit::Hearts, Rank::Ace)];
        let (w, h) = hand_pixel_size(1);
        let mut fb = PixelBuffer::new(w, h);
        draw_hand(&mut fb, &cards, &[], None, None);
        let count_no_offsets = count_pixels(&fb, |p| !p.is_transparent());
        assert!(count_no_offsets > 0, "should render pixels without offsets");
    }

    #[test]
    fn test_draw_hand_fully_clipped_card_draws_nothing() {
        let cards = [Card::new(Suit::Hearts, Rank::Ace)];
        let (w, h) = hand_pixel_size(1);
        let mut fb = PixelBuffer::new(w, h);
        // y_offset = -(CARD_H + SHADOW_OFFSET) means fully clipped
        let offsets = vec![-(CARD_H + SHADOW_OFFSET)];
        draw_hand(&mut fb, &cards, &[], Some(&offsets), None);
        let visible = count_pixels(&fb, |p| !p.is_transparent());
        assert_eq!(visible, 0, "fully clipped card should draw nothing");
    }

    #[test]
    fn test_draw_hand_y_offset_zero_renders_normally() {
        let cards = [Card::new(Suit::Hearts, Rank::Ace)];
        let (w, h) = hand_pixel_size(1);

        let mut fb_none = PixelBuffer::new(w, h);
        draw_hand(&mut fb_none, &cards, &[], None, None);
        let count_none = count_pixels(&fb_none, |p| !p.is_transparent());

        let mut fb_zero = PixelBuffer::new(w, h);
        draw_hand(&mut fb_zero, &cards, &[], Some(&[0]), None);
        let count_zero = count_pixels(&fb_zero, |p| !p.is_transparent());

        assert_eq!(count_none, count_zero, "y_offset=0 should render same as None");
    }

    #[test]
    fn test_draw_hand_partial_offset_shifts_card() {
        let cards = [Card::new(Suit::Hearts, Rank::Ace)];
        let (w, h) = hand_pixel_size(1);

        let mut fb_full = PixelBuffer::new(w, h);
        draw_hand(&mut fb_full, &cards, &[], Some(&[0]), None);
        let count_full = count_pixels(&fb_full, |p| !p.is_transparent());

        let mut fb_partial = PixelBuffer::new(w, h);
        draw_hand(&mut fb_partial, &cards, &[], Some(&[-(CARD_H / 2)]), None);
        let count_partial = count_pixels(&fb_partial, |p| !p.is_transparent());

        assert!(
            count_partial < count_full,
            "partial offset should draw fewer pixels: {} vs {}",
            count_partial,
            count_full
        );
    }

    // ── Flip animation tests ─────────────────────────────────────────────────

    #[test]
    fn test_flip_at_zero_shows_card_back() {
        let (w, h) = ((CARD_W + SHADOW_OFFSET) as usize, (CARD_H + SHADOW_OFFSET) as usize);
        let mut fb = PixelBuffer::new(w, h);
        let card = Card::new(Suit::Hearts, Rank::Ace);
        draw_card_flip(&mut fb, 0, 0, &card, 0.0);
        assert!(has_any_pixel(&fb, |p| p == CARD_BACK), "flip at 0.0 should show card back");
        assert!(!has_any_pixel(&fb, |p| p == CARD_FACE), "flip at 0.0 should not show card face");
    }

    #[test]
    fn test_flip_at_half_renders_nothing() {
        let (w, h) = ((CARD_W + SHADOW_OFFSET) as usize, (CARD_H + SHADOW_OFFSET) as usize);
        let mut fb = PixelBuffer::new(w, h);
        let card = Card::new(Suit::Hearts, Rank::Ace);
        draw_card_flip(&mut fb, 0, 0, &card, 0.5);
        let visible = count_pixels(&fb, |p| !p.is_transparent());
        assert_eq!(visible, 0, "flip at 0.5 should render zero-width card");
    }

    #[test]
    fn test_flip_at_one_shows_card_face() {
        let (w, h) = ((CARD_W + SHADOW_OFFSET) as usize, (CARD_H + SHADOW_OFFSET) as usize);
        let mut fb = PixelBuffer::new(w, h);
        let card = Card::new(Suit::Hearts, Rank::Ace);
        draw_card_flip(&mut fb, 0, 0, &card, 1.0);
        assert!(has_any_pixel(&fb, |p| p == CARD_FACE), "flip at 1.0 should show card face");
        assert!(!has_any_pixel(&fb, |p| p == CARD_BACK), "flip at 1.0 should not show card back");
    }

    #[test]
    fn test_flip_partial_progress_narrower() {
        let (w, h) = ((CARD_W + SHADOW_OFFSET) as usize, (CARD_H + SHADOW_OFFSET) as usize);
        let card = Card::new(Suit::Spades, Rank::King);

        let mut fb_full = PixelBuffer::new(w, h);
        draw_card_flip(&mut fb_full, 0, 0, &card, 0.0);
        let count_full = count_pixels(&fb_full, |p| !p.is_transparent());

        let mut fb_partial = PixelBuffer::new(w, h);
        draw_card_flip(&mut fb_partial, 0, 0, &card, 0.25);
        let count_partial = count_pixels(&fb_partial, |p| !p.is_transparent());

        assert!(
            count_partial < count_full,
            "partial flip should render fewer pixels: {} vs {}",
            count_partial,
            count_full
        );
    }

    #[test]
    fn test_draw_hand_flip_card_overrides_face_down() {
        let cards = [
            Card::new(Suit::Hearts, Rank::Ace),
            Card::new(Suit::Spades, Rank::King),
        ];
        let (w, h) = hand_pixel_size(2);

        // Without flip_card: second card is face-down (back)
        let mut fb_back = PixelBuffer::new(w, h);
        draw_hand(&mut fb_back, &cards, &[1], None, None);
        assert!(has_any_pixel(&fb_back, |p| p == CARD_BACK), "face-down card should show back");

        // With flip_card at progress=1.0: second card shows face via flip renderer
        let mut fb_flip = PixelBuffer::new(w, h);
        draw_hand(&mut fb_flip, &cards, &[1], None, Some((1, 1.0)));
        assert!(
            !has_any_pixel(&fb_flip, |p| p == CARD_BACK),
            "flip_card at 1.0 should override face-down, no back pixels"
        );
    }
}
