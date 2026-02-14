use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::game::card::Card;
use crate::game::hand::HandValue;
use crate::tui::card_render::{draw_hand, hand_pixel_size};
use crate::tui::framebuffer::PixelBuffer;

/// A widget that displays a hand of cards with a label and value.
pub struct HandWidget<'a> {
    label: &'a str,
    cards: &'a [Card],
    value: HandValue,
    face_down_indices: Vec<usize>,
    highlight: bool,
}

impl<'a> HandWidget<'a> {
    pub fn new(label: &'a str, cards: &'a [Card], value: HandValue) -> Self {
        Self {
            label,
            cards,
            value,
            face_down_indices: Vec::new(),
            highlight: false,
        }
    }

    pub fn face_down(mut self, indices: Vec<usize>) -> Self {
        self.face_down_indices = indices;
        self
    }

    pub fn highlight(mut self, highlight: bool) -> Self {
        self.highlight = highlight;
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
        draw_hand(&mut pixel_buf, self.cards, &self.face_down_indices);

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
