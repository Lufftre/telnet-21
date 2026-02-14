use claude_crew::game::card::{Card, Rank, Suit};
use claude_crew::game::hand::HandValue;
use claude_crew::tui::widgets::HandWidget;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

/// Render a HandWidget into a fresh buffer and return it.
fn render_hand(cards: &[Card], value: HandValue, width: u16, height: u16) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::empty(area);
    let widget = HandWidget::new("Test", cards, value);
    widget.render(area, &mut buf);
    buf
}

#[test]
fn test_hand_widget_renders_without_panic() {
    let cards = [
        Card::new(Suit::Hearts, Rank::Ace),
        Card::new(Suit::Spades, Rank::King),
    ];
    let _ = render_hand(&cards, HandValue::Value(21), 30, 14);
}

#[test]
fn test_hand_widget_empty_hand_renders() {
    let buf = render_hand(&[], HandValue::Value(0), 30, 14);
    // Label should be present
    let content: String = (0..30).map(|x| buf.cell((x, 0)).unwrap().symbol().to_string()).collect();
    assert!(content.contains("Test"));
}

#[test]
fn test_hand_widget_buffer_contains_halfblock_chars() {
    let cards = [Card::new(Suit::Hearts, Rank::Ace)];
    let buf = render_hand(&cards, HandValue::Value(11), 20, 14);
    let mut found_halfblock = false;
    for y in 0..14 {
        for x in 0..20 {
            let sym = buf.cell((x, y)).unwrap().symbol();
            if sym == "\u{2580}" || sym == "\u{2584}" {
                found_halfblock = true;
                break;
            }
        }
        if found_halfblock {
            break;
        }
    }
    assert!(found_halfblock, "buffer should contain half-block characters (▀ or ▄)");
}

#[test]
fn test_hand_widget_buffer_has_colors() {
    let cards = [Card::new(Suit::Hearts, Rank::Ace)];
    let buf = render_hand(&cards, HandValue::Value(11), 20, 14);
    let mut found_rgb = false;
    for y in 0..14 {
        for x in 0..20 {
            let cell = buf.cell((x, y)).unwrap();
            if matches!(cell.fg, ratatui::style::Color::Rgb(_, _, _)) {
                found_rgb = true;
                break;
            }
        }
        if found_rgb {
            break;
        }
    }
    assert!(found_rgb, "buffer should contain RGB-colored cells");
}

#[test]
fn test_hand_widget_label_shows_value() {
    let cards = [Card::new(Suit::Spades, Rank::King)];
    let buf = render_hand(&cards, HandValue::Value(10), 30, 14);
    let label: String = (0..30).map(|x| buf.cell((x, 0)).unwrap().symbol().to_string()).collect();
    assert!(label.contains("10"), "label should show hand value");
}

#[test]
fn test_hand_widget_bust_label() {
    let cards = [Card::new(Suit::Spades, Rank::King)];
    let buf = render_hand(&cards, HandValue::Bust, 30, 14);
    let label: String = (0..30).map(|x| buf.cell((x, 0)).unwrap().symbol().to_string()).collect();
    assert!(label.contains("BUST"), "label should show BUST");
}

#[test]
fn test_hand_widget_face_down_card() {
    let cards = [Card::new(Suit::Hearts, Rank::Ace)];
    let area = Rect::new(0, 0, 20, 14);
    let mut buf = Buffer::empty(area);
    let widget = HandWidget::new("Dealer", &cards, HandValue::Value(11)).face_down(vec![0]);
    widget.render(area, &mut buf);
    // Should still render (with back pattern) without panic
    let mut found_halfblock = false;
    for y in 0..14 {
        for x in 0..20 {
            let sym = buf.cell((x, y)).unwrap().symbol();
            if sym == "\u{2580}" || sym == "\u{2584}" {
                found_halfblock = true;
                break;
            }
        }
        if found_halfblock {
            break;
        }
    }
    assert!(found_halfblock, "face-down card should still render half-block pixels");
}

#[test]
fn test_hand_widget_small_area_no_panic() {
    let cards = [Card::new(Suit::Hearts, Rank::Ace)];
    // Very small area — should not panic
    let area = Rect::new(0, 0, 3, 1);
    let mut buf = Buffer::empty(area);
    let widget = HandWidget::new("Test", &cards, HandValue::Value(11));
    widget.render(area, &mut buf);
    // Height < 2 exits early, so no card rendering — just verify no panic
}
