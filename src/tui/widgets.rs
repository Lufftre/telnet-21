use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Widget};

use crate::game::card::Card;
use crate::game::hand::HandValue;
use crate::game::state::RoundResult;
use crate::tui::card_render::{draw_hand, hand_pixel_size};
use crate::tui::framebuffer::PixelBuffer;

/// A widget that displays a hand of cards with a label and value.
pub struct HandWidget<'a> {
    label: &'a str,
    cards: &'a [Card],
    value: HandValue,
    face_down_indices: Vec<usize>,
    highlight: bool,
    is_soft: bool,
    y_offsets: Option<Vec<i32>>,
    flip_card: Option<(usize, f32)>,
}

impl<'a> HandWidget<'a> {
    pub fn new(label: &'a str, cards: &'a [Card], value: HandValue) -> Self {
        Self {
            label,
            cards,
            value,
            face_down_indices: Vec::new(),
            highlight: false,
            is_soft: false,
            y_offsets: None,
            flip_card: None,
        }
    }

    pub fn flip_card(mut self, index: usize, progress: f32) -> Self {
        self.flip_card = Some((index, progress));
        self
    }

    pub fn face_down(mut self, indices: Vec<usize>) -> Self {
        self.face_down_indices = indices;
        self
    }

    pub fn highlight(mut self, highlight: bool) -> Self {
        self.highlight = highlight;
        self
    }

    pub fn soft(mut self, is_soft: bool) -> Self {
        self.is_soft = is_soft;
        self
    }

    pub fn y_offsets(mut self, offsets: Vec<i32>) -> Self {
        self.y_offsets = Some(offsets);
        self
    }
}

impl Widget for HandWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.height < 2 {
            return;
        }

        let style = if self.highlight {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::White)
        };

        // Render label line
        let value_str = match self.value {
            HandValue::Value(v) if self.is_soft => format!(" (Soft {})", v),
            HandValue::Value(v) => format!(" ({})", v),
            HandValue::Bust => " (BUST)".to_string(),
        };

        let label_line = Line::from(vec![
            Span::styled(self.label, style),
            Span::styled(&value_str, style),
        ]);
        buf.set_line(area.x, area.y, &label_line, area.width);

        // Render cards via pixel framebuffer
        if self.cards.is_empty() {
            return;
        }

        let (pw, ph) = hand_pixel_size(self.cards.len());
        if pw == 0 || ph == 0 {
            return;
        }

        let mut pixel_buf = PixelBuffer::new(pw, ph);
        draw_hand(
            &mut pixel_buf,
            self.cards,
            &self.face_down_indices,
            self.y_offsets.as_deref(),
            self.flip_card,
        );

        let card_area = Rect {
            x: area.x + 1,
            y: area.y + 1,
            width: area.width.saturating_sub(1).min(pw as u16),
            height: area.height.saturating_sub(1).min(ph.div_ceil(2) as u16),
        };
        pixel_buf.render_to_buffer(buf, card_area);
    }
}

/// A widget that displays the current chip count and bet.
pub struct ChipDisplay {
    chips: u32,
    current_bet: u32,
}

impl ChipDisplay {
    pub fn new(chips: u32, current_bet: u32) -> Self {
        Self { chips, current_bet }
    }
}

impl Widget for ChipDisplay {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let text = if self.current_bet > 0 {
            format!(" Chips: {} | Bet: {}", self.chips, self.current_bet)
        } else {
            format!(" Chips: {}", self.chips)
        };

        let line = Line::from(Span::styled(
            text,
            Style::default().fg(Color::Green),
        ));
        buf.set_line(area.x, area.y, &line, area.width);
    }
}

/// A modal overlay for placing bets, rendered centered on the screen.
pub struct BettingModal<'a> {
    chips: u32,
    bet_input: &'a str,
    min_bet: u32,
    max_bet: u32,
}

impl<'a> BettingModal<'a> {
    pub fn new(chips: u32, bet_input: &'a str, min_bet: u32, max_bet: u32) -> Self {
        Self {
            chips,
            bet_input,
            min_bet,
            max_bet,
        }
    }
}

impl Widget for BettingModal<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title(Span::styled(
                " Place Your Bet ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ));

        let inner = block.inner(area);
        block.render(area, buf);

        if inner.height == 0 || inner.width == 0 {
            return;
        }

        let mut y = inner.y;
        let max_y = inner.y + inner.height;

        // Blank line
        y += 1;

        // Chips line
        if y < max_y {
            let line = Line::from(Span::styled(
                format!("  Chips: ${}", self.chips),
                Style::default().fg(Color::White),
            ));
            buf.set_line(inner.x, y, &line, inner.width);
            y += 1;
        }

        // Blank line
        y += 1;

        // Bet input line
        if y < max_y {
            let input_text = if self.bet_input.is_empty() {
                "  Bet: $_".to_string()
            } else {
                format!("  Bet: ${}_", self.bet_input)
            };
            let line = Line::from(Span::styled(
                input_text,
                Style::default().fg(Color::Yellow),
            ));
            buf.set_line(inner.x, y, &line, inner.width);
            y += 1;
        }

        // Blank line
        y += 1;

        // Min/Max line
        if y < max_y {
            let line = Line::from(Span::styled(
                format!("  Min: ${}  Max: ${}", self.min_bet, self.max_bet),
                Style::default().fg(Color::DarkGray),
            ));
            buf.set_line(inner.x, y, &line, inner.width);
            y += 1;
        }

        // Enter to confirm
        if y < max_y {
            let line = Line::from(Span::styled(
                "  Enter to confirm",
                Style::default().fg(Color::DarkGray),
            ));
            buf.set_line(inner.x, y, &line, inner.width);
        }
    }
}

/// Format cards as compact text for narrow slots.
///
/// Uses `Card::Display` which produces `"A♥"`, `"10♠"`, etc.
pub fn format_cards_text(cards: &[Card]) -> String {
    cards
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A widget that renders one player's seat at the multiplayer table.
pub struct PlayerSlotWidget<'a> {
    /// Player name.
    name: &'a str,
    /// Their cards (visible to all players).
    cards: &'a [Card],
    /// Hand value.
    value: HandValue,
    /// Total bet across all hands.
    bet: u32,
    /// Per-hand results (if in resolution phase).
    results: &'a [RoundResult],
    /// True if this is the viewer's own seat.
    is_self: bool,
    /// True if this player is currently acting.
    is_active: bool,
    /// True if this player has placed their bet.
    has_bet: bool,
    /// Phase-specific status text.
    status: &'a str,
    /// Number of hands (for split indicator).
    hand_count: usize,
    /// Active hand index (for split indicator).
    active_hand_idx: usize,
    /// True if the current hand is soft (ace counted as 11).
    is_soft: bool,
    /// Per-hand bet amounts for result badge chip deltas.
    hand_bets: Vec<u32>,
    /// Per-card Y offsets for deal animation.
    y_offsets: Option<Vec<i32>>,
    /// Flip animation for a specific card: (card_index, progress 0.0..1.0).
    flip_card: Option<(usize, f32)>,
}

impl<'a> PlayerSlotWidget<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: &'a str,
        cards: &'a [Card],
        value: HandValue,
        bet: u32,
        results: &'a [RoundResult],
        is_self: bool,
        is_active: bool,
        has_bet: bool,
        status: &'a str,
        hand_count: usize,
        active_hand_idx: usize,
    ) -> Self {
        Self {
            name,
            cards,
            value,
            bet,
            results,
            is_self,
            is_active,
            has_bet,
            status,
            hand_count,
            active_hand_idx,
            is_soft: false,
            hand_bets: Vec::new(),
            y_offsets: None,
            flip_card: None,
        }
    }

    pub fn soft(mut self, is_soft: bool) -> Self {
        self.is_soft = is_soft;
        self
    }

    pub fn hand_bets(mut self, bets: Vec<u32>) -> Self {
        self.hand_bets = bets;
        self
    }

    pub fn y_offsets(mut self, offsets: Vec<i32>) -> Self {
        self.y_offsets = Some(offsets);
        self
    }

    pub fn flip_card(mut self, index: usize, progress: f32) -> Self {
        self.flip_card = Some((index, progress));
        self
    }
}

impl Widget for PlayerSlotWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.height < 3 || area.width < 5 {
            return;
        }

        // Border color: Yellow=active, Cyan=self, DarkGray=others
        let border_color = if self.is_active {
            Color::Yellow
        } else if self.is_self {
            Color::Cyan
        } else {
            Color::DarkGray
        };

        // Title: name with "(You)" suffix if self
        let title = if self.is_self {
            format!(" {} (You) ", self.name)
        } else {
            format!(" {} ", self.name)
        };

        let title_style = if self.is_self {
            Style::default()
                .fg(border_color)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(border_color)
        };

        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(border_color))
            .title(Span::styled(title, title_style));

        let inner = block.inner(area);
        block.render(area, buf);

        if inner.height == 0 || inner.width == 0 {
            return;
        }

        let mut y = inner.y;
        let max_y = inner.y + inner.height;

        // Cards rendering: pixel-art if inner width >= 23, text otherwise
        if !self.cards.is_empty() && y < max_y {
            if inner.width >= 23 {
                // Pixel-art rendering via HandWidget's card logic
                let (pw, ph) = hand_pixel_size(self.cards.len());
                if pw > 0 && ph > 0 {
                    let mut pixel_buf = PixelBuffer::new(pw, ph);
                    draw_hand(
                        &mut pixel_buf,
                        self.cards,
                        &[],
                        self.y_offsets.as_deref(),
                        self.flip_card,
                    );
                    let card_rows = ph.div_ceil(2) as u16;
                    let avail = (max_y - y).min(card_rows);
                    let card_area = Rect {
                        x: inner.x,
                        y,
                        width: inner.width.min(pw as u16),
                        height: avail,
                    };
                    pixel_buf.render_to_buffer(buf, card_area);
                    y += avail;
                }
            } else {
                // Compact text rendering
                let card_text = format_cards_text(self.cards);
                let value_str = match self.value {
                    HandValue::Value(v) if self.is_soft => format!(" (Soft {})", v),
                    HandValue::Value(v) => format!(" ({})", v),
                    HandValue::Bust => " (BUST)".to_string(),
                };
                let text = format!("{card_text}{value_str}");
                let style = if self.is_active {
                    Style::default().fg(Color::Yellow)
                } else if self.is_self {
                    Style::default().fg(Color::White)
                } else {
                    Style::default().fg(Color::DarkGray)
                };
                let line = Line::from(Span::styled(text, style));
                buf.set_line(inner.x, y, &line, inner.width);
                y += 1;
            }
        }

        // Split hand indicator
        if self.hand_count > 1 && y < max_y {
            let split_text = format!(
                "Hand {}/{}",
                self.active_hand_idx + 1,
                self.hand_count
            );
            let line = Line::from(Span::styled(
                split_text,
                Style::default().fg(Color::DarkGray),
            ));
            buf.set_line(inner.x, y, &line, inner.width);
            y += 1;
        }

        // Value line (only for pixel-art mode since text mode includes it inline)
        if !self.cards.is_empty() && inner.width >= 23 && y < max_y {
            let value_str = match self.value {
                HandValue::Value(v) if self.is_soft => format!("(Soft {})", v),
                HandValue::Value(v) => format!("({})", v),
                HandValue::Bust => "(BUST)".to_string(),
            };
            let style = if self.is_active {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default().fg(Color::White)
            };
            let line = Line::from(Span::styled(value_str, style));
            buf.set_line(inner.x, y, &line, inner.width);
            y += 1;
        }

        // Bet line
        if self.has_bet && self.bet > 0 && y < max_y {
            let bet_text = format!("Bet: ${}", self.bet);
            let line = Line::from(Span::styled(
                bet_text,
                Style::default().fg(Color::Green),
            ));
            buf.set_line(inner.x, y, &line, inner.width);
            y += 1;
        }

        // Results with colored background badges and chip deltas
        if !self.results.is_empty() && y < max_y {
            let mut spans: Vec<Span> = Vec::new();
            for (i, r) in self.results.iter().enumerate() {
                if i > 0 {
                    spans.push(Span::raw(" "));
                }
                let bet = self.hand_bets.get(i).copied().unwrap_or(0);
                let (label, delta, style) = match r {
                    RoundResult::Win => (
                        "WIN",
                        format!("+${bet}"),
                        Style::default().fg(Color::Black).bg(Color::Green).add_modifier(Modifier::BOLD),
                    ),
                    RoundResult::Blackjack => (
                        "BJ!",
                        format!("+${}", bet * 3 / 2),
                        Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD),
                    ),
                    RoundResult::Lose => (
                        "LOSE",
                        format!("-${bet}"),
                        Style::default().fg(Color::White).bg(Color::Red),
                    ),
                    RoundResult::Bust => (
                        "BUST",
                        format!("-${bet}"),
                        Style::default().fg(Color::White).bg(Color::Red),
                    ),
                    RoundResult::Push => (
                        "PUSH",
                        "$0".to_string(),
                        Style::default().fg(Color::White).bg(Color::DarkGray),
                    ),
                };
                spans.push(Span::styled(format!(" {label} {delta} "), style));
            }
            let line = Line::from(spans);
            buf.set_line(inner.x, y, &line, inner.width);
            y += 1;
        }

        // Status text
        if !self.status.is_empty() && y < max_y {
            let line = Line::from(Span::styled(
                self.status,
                Style::default().fg(Color::DarkGray),
            ));
            buf.set_line(inner.x, y, &line, inner.width);
        }
    }
}
