use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::game::card::Card;
use crate::game::hand::HandValue;
use crate::tui::cards::render_hand_cards;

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

        // Render card art
        let card_lines = render_hand_cards(self.cards, &self.face_down_indices);
        for (i, line) in card_lines.iter().enumerate() {
            let y = area.y + 1 + i as u16;
            if y >= area.y + area.height {
                break;
            }
            let span = Span::styled(line.as_str(), Style::default().fg(Color::White));
            buf.set_line(area.x + 1, y, &Line::from(span), area.width.saturating_sub(1));
        }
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
