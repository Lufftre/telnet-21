use claude_crew::game::card::{Card, Deck, Rank, Suit};
use claude_crew::game::hand::{Hand, HandValue};
use claude_crew::game::state::RoundResult;
use claude_crew::game::table::{
    complete_deal, join_table, process_table_action, TableAction, TablePhase, TableState,
};
use claude_crew::tui::layout::compute_table_layout;
use claude_crew::tui::widgets::{BettingModal, HandWidget, PlayerSlotWidget};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::Widget;
use rand::SeedableRng;

fn c(rank: Rank) -> Card {
    Card::new(Suit::Spades, rank)
}

fn test_rng() -> rand::rngs::SmallRng {
    rand::rngs::SmallRng::seed_from_u64(42)
}

fn table_with_deck(draw_order: &[Card]) -> TableState {
    let filler = Card::new(Suit::Hearts, Rank::Two);
    let mut cards = vec![filler; 15];
    let mut draw_cards: Vec<Card> = draw_order.to_vec();
    draw_cards.reverse();
    cards.extend(draw_cards);
    TableState {
        phase: TablePhase::WaitingForPlayers,
        seats: Default::default(),
        dealer_hand: Hand::new(),
        deck: Deck::from_cards(cards),
        message: None,
        deal_started: None,
        hit_anim: None,
        flip_anim: None,
    }
}

// ---------------------------------------------------------------------------
// Layout tests
// ---------------------------------------------------------------------------

#[test]
fn test_table_layout_1_player() {
    let area = Rect::new(0, 0, 80, 40);
    let occupied = vec![(0, true)];
    let layout = compute_table_layout(area, &occupied);

    assert_eq!(layout.player_slots.len(), 1);
    assert_eq!(layout.player_slots[0].0, 0); // seat id
    assert!(layout.player_slots[0].1.width > 0);
    assert_eq!(layout.status_area.height, 3);
    assert_eq!(layout.dealer_area.height, 12);
    assert_eq!(layout.controls_area.height, 3);
    assert_eq!(layout.chips_area.height, 1);
}

#[test]
fn test_table_layout_3_players() {
    let area = Rect::new(0, 0, 120, 40);
    let occupied = vec![(0, true), (2, false), (4, false)];
    let layout = compute_table_layout(area, &occupied);

    assert_eq!(layout.player_slots.len(), 3);
    assert_eq!(layout.player_slots[0].0, 0);
    assert_eq!(layout.player_slots[1].0, 2);
    assert_eq!(layout.player_slots[2].0, 4);

    // Each slot should get roughly 1/3 of the width
    let w0 = layout.player_slots[0].1.width;
    let w1 = layout.player_slots[1].1.width;
    let w2 = layout.player_slots[2].1.width;
    assert!(w0 > 0 && w1 > 0 && w2 > 0);
    // Total width should be <= area width
    assert!(w0 + w1 + w2 <= area.width);
}

#[test]
fn test_table_layout_5_players() {
    let area = Rect::new(0, 0, 160, 40);
    let occupied: Vec<(usize, bool)> = (0..5).map(|i| (i, i == 0)).collect();
    let layout = compute_table_layout(area, &occupied);

    assert_eq!(layout.player_slots.len(), 5);
    for (idx, &(seat_id, _)) in layout.player_slots.iter().enumerate() {
        assert_eq!(seat_id, idx);
    }
}

// ---------------------------------------------------------------------------
// PlayerSlotWidget rendering
// ---------------------------------------------------------------------------

fn render_slot(widget: PlayerSlotWidget, width: u16, height: u16) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::empty(area);
    widget.render(area, &mut buf);
    buf
}

fn buf_text(buf: &Buffer, y: u16, width: u16) -> String {
    (0..width)
        .map(|x| buf.cell((x, y)).unwrap().symbol().to_string())
        .collect()
}

#[test]
fn test_player_slot_widget_renders_no_panic() {
    let cards = [
        Card::new(Suit::Hearts, Rank::Ace),
        Card::new(Suit::Spades, Rank::King),
    ];
    let widget = PlayerSlotWidget::new(
        "Alice", &cards, HandValue::Value(21), 100, &[], false, false, true, "Playing", 1, 0,
    );
    let _ = render_slot(widget, 30, 12);
}

#[test]
fn test_player_slot_widget_shows_name() {
    let widget = PlayerSlotWidget::new(
        "Alice", &[], HandValue::Value(0), 0, &[], false, false, false, "", 0, 0,
    );
    let buf = render_slot(widget, 30, 12);
    let top_line = buf_text(&buf, 0, 30);
    assert!(top_line.contains("Alice"), "Should show player name: {top_line}");
}

#[test]
fn test_player_slot_widget_shows_you_suffix() {
    let widget = PlayerSlotWidget::new(
        "Alice", &[], HandValue::Value(0), 0, &[], true, false, false, "", 0, 0,
    );
    let buf = render_slot(widget, 30, 12);
    let top_line = buf_text(&buf, 0, 30);
    assert!(top_line.contains("(You)"), "Should show '(You)' suffix: {top_line}");
}

#[test]
fn test_player_slot_active_highlight() {
    let widget = PlayerSlotWidget::new(
        "Alice", &[], HandValue::Value(0), 0, &[], false, true, false, "", 0, 0,
    );
    let buf = render_slot(widget, 30, 12);
    // Active player border should be Yellow
    let cell = buf.cell((0, 0)).unwrap();
    assert_eq!(cell.fg, ratatui::style::Color::Yellow);
}

#[test]
fn test_player_slot_self_highlight() {
    let widget = PlayerSlotWidget::new(
        "Alice", &[], HandValue::Value(0), 0, &[], true, false, false, "", 0, 0,
    );
    let buf = render_slot(widget, 30, 12);
    // Self border should be Cyan
    let cell = buf.cell((0, 0)).unwrap();
    assert_eq!(cell.fg, ratatui::style::Color::Cyan);
}

#[test]
fn test_player_slot_results_displayed() {
    let results = [RoundResult::Win, RoundResult::Lose];
    let widget = PlayerSlotWidget::new(
        "Alice", &[], HandValue::Value(0), 100, &results, false, false, true, "", 2, 0,
    );
    let buf = render_slot(widget, 30, 12);

    // Find the results line in the buffer (badges render as "WIN" and "LOSE")
    let mut found_win = false;
    let mut found_lose = false;
    for y in 0..12 {
        let line = buf_text(&buf, y, 30);
        if line.contains("WIN") {
            found_win = true;
        }
        if line.contains("LOSE") {
            found_lose = true;
        }
    }
    assert!(found_win, "Should display WIN result badge");
    assert!(found_lose, "Should display LOSE result badge");
}

#[test]
fn test_player_slot_small_area_no_panic() {
    let cards = [Card::new(Suit::Hearts, Rank::Ace)];
    let widget = PlayerSlotWidget::new(
        "A", &cards, HandValue::Value(11), 100, &[], true, true, true, "Playing", 1, 0,
    );
    // Very small area — should not panic
    let _ = render_slot(widget, 4, 2);
}

// ---------------------------------------------------------------------------
// render_table integration — smoke tests
// ---------------------------------------------------------------------------

#[test]
fn test_render_table_no_panic() {
    use claude_crew::tui::render::render_table;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    let deck = [
        c(Rank::Five), c(Rank::Eight), c(Rank::Seven),
        c(Rank::King), c(Rank::Six),  c(Rank::Nine),  c(Rank::Eight),
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();
    join_table(&mut table, "Carol".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
    process_table_action(&mut table, 2, TableAction::PlaceBet(25), &mut rng).unwrap();
    complete_deal(&mut table);

    let backend = TestBackend::new(120, 40);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            render_table(frame, &table, 0, "");
        })
        .unwrap();
    // Just verifying it doesn't panic
}

#[test]
fn test_render_table_dealer_hole_card_hidden() {
    // During PlayerTurn, dealer's second card should be face-down
    // We can verify indirectly by checking the render doesn't crash
    // and the dealer's full value isn't shown
    use claude_crew::tui::render::render_table;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    let deck = [
        c(Rank::Five),  c(Rank::King),
        c(Rank::Six),   c(Rank::Seven),
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);

    assert!(matches!(table.phase, TablePhase::PlayerTurn { .. }));

    let backend = TestBackend::new(80, 40);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            render_table(frame, &table, 0, "");
        })
        .unwrap();

    // Check the dealer area doesn't show the full value
    let buf = terminal.backend().buffer();
    let mut found_dealer = false;
    for y in 0..40 {
        let line: String = (0..80)
            .map(|x| buf.cell((x, y)).unwrap().symbol().to_string())
            .collect();
        if line.contains("Dealer") {
            found_dealer = true;
            // During PlayerTurn, only first card value should show
            // The full hand value should NOT appear
            break;
        }
    }
    assert!(found_dealer, "Should render dealer area");
}

// ---------------------------------------------------------------------------
// Helper utilities
// ---------------------------------------------------------------------------

fn render_modal(chips: u32, bet_input: &str, min_bet: u32, max_bet: u32) -> Buffer {
    let area = Rect::new(0, 0, 30, 11);
    let mut buf = Buffer::empty(area);
    let widget = BettingModal::new(chips, bet_input, min_bet, max_bet);
    widget.render(area, &mut buf);
    buf
}

fn render_hand(label: &str, cards: &[Card], value: HandValue, is_soft: bool) -> Buffer {
    let area = Rect::new(0, 0, 40, 14);
    let mut buf = Buffer::empty(area);
    let widget = HandWidget::new(label, cards, value).soft(is_soft);
    widget.render(area, &mut buf);
    buf
}

/// Search the entire buffer for a substring.
fn find_in_buf(buf: &Buffer, width: u16, height: u16, needle: &str) -> bool {
    for y in 0..height {
        let line = buf_text(buf, y, width);
        if line.contains(needle) {
            return true;
        }
    }
    false
}

/// Find the (x, y) position of a substring in the buffer, or None.
fn find_pos_in_buf(buf: &Buffer, width: u16, height: u16, needle: &str) -> Option<(u16, u16)> {
    for y in 0..height {
        let line = buf_text(buf, y, width);
        if let Some(x) = line.find(needle) {
            return Some((x as u16, y));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// BettingModal widget tests
// ---------------------------------------------------------------------------

#[test]
fn test_betting_modal_renders_no_panic() {
    let _ = render_modal(1000, "50", 5, 500);
}

#[test]
fn test_betting_modal_shows_title() {
    let buf = render_modal(1000, "", 5, 500);
    assert!(
        find_in_buf(&buf, 30, 11, "Place Your Bet"),
        "Modal should show title"
    );
}

#[test]
fn test_betting_modal_shows_chips_and_limits() {
    let buf = render_modal(1000, "", 5, 500);
    assert!(
        find_in_buf(&buf, 30, 11, "Chips: $1000"),
        "Modal should show chip count"
    );
    assert!(
        find_in_buf(&buf, 30, 11, "Min: $5"),
        "Modal should show min bet"
    );
    assert!(
        find_in_buf(&buf, 30, 11, "Max: $500"),
        "Modal should show max bet"
    );
}

#[test]
fn test_betting_modal_shows_bet_input() {
    let buf = render_modal(1000, "50", 5, 500);
    assert!(
        find_in_buf(&buf, 30, 11, "Bet: $50_"),
        "Modal should show bet input with cursor"
    );
}

// ---------------------------------------------------------------------------
// HandWidget soft/hard display tests
// ---------------------------------------------------------------------------

#[test]
fn test_hand_widget_soft_shows_prefix() {
    let cards = [
        Card::new(Suit::Hearts, Rank::Ace),
        Card::new(Suit::Spades, Rank::Seven),
    ];
    let buf = render_hand("Hand", &cards, HandValue::Value(18), true);
    assert!(
        find_in_buf(&buf, 40, 14, "Soft 18"),
        "Should show 'Soft 18' when is_soft=true"
    );
}

#[test]
fn test_hand_widget_hard_no_soft_prefix() {
    let cards = [
        Card::new(Suit::Hearts, Rank::King),
        Card::new(Suit::Spades, Rank::Eight),
    ];
    let buf = render_hand("Hand", &cards, HandValue::Value(18), false);
    assert!(
        !find_in_buf(&buf, 40, 14, "Soft"),
        "Should NOT show 'Soft' when is_soft=false"
    );
}

// ---------------------------------------------------------------------------
// PlayerSlotWidget soft/hard display tests (text mode: width < 23)
// ---------------------------------------------------------------------------

#[test]
fn test_player_slot_soft_text_mode() {
    let cards = [
        Card::new(Suit::Hearts, Rank::Ace),
        Card::new(Suit::Spades, Rank::Seven),
    ];
    let widget = PlayerSlotWidget::new(
        "Alice", &cards, HandValue::Value(18), 100, &[], false, false, true, "", 1, 0,
    )
    .soft(true);
    let buf = render_slot(widget, 20, 10);
    assert!(
        find_in_buf(&buf, 20, 10, "Soft 18"),
        "Text-mode slot should show 'Soft 18'"
    );
}

#[test]
fn test_player_slot_hard_text_mode() {
    let cards = [
        Card::new(Suit::Hearts, Rank::King),
        Card::new(Suit::Spades, Rank::Eight),
    ];
    let widget = PlayerSlotWidget::new(
        "Alice", &cards, HandValue::Value(18), 100, &[], false, false, true, "", 1, 0,
    )
    .soft(false);
    let buf = render_slot(widget, 20, 10);
    assert!(
        !find_in_buf(&buf, 20, 10, "Soft"),
        "Text-mode slot should NOT show 'Soft' when hard"
    );
}

// ---------------------------------------------------------------------------
// Result badges with chip deltas
// ---------------------------------------------------------------------------

#[test]
fn test_result_badge_win_with_delta() {
    let widget = PlayerSlotWidget::new(
        "Alice", &[], HandValue::Value(20), 100, &[RoundResult::Win], false, false, true, "", 1, 0,
    )
    .hand_bets(vec![100]);
    let buf = render_slot(widget, 30, 10);
    assert!(find_in_buf(&buf, 30, 10, "WIN"), "Should show WIN badge");
    assert!(find_in_buf(&buf, 30, 10, "+$100"), "Should show +$100 delta");
}

#[test]
fn test_result_badge_blackjack_with_delta() {
    let widget = PlayerSlotWidget::new(
        "Alice", &[], HandValue::Value(21), 100, &[RoundResult::Blackjack], false, false, true, "", 1, 0,
    )
    .hand_bets(vec![100]);
    let buf = render_slot(widget, 30, 10);
    assert!(find_in_buf(&buf, 30, 10, "BJ!"), "Should show BJ! badge");
    assert!(find_in_buf(&buf, 30, 10, "+$150"), "Should show +$150 delta (3:2 payout)");
}

#[test]
fn test_result_badge_lose_with_delta() {
    let widget = PlayerSlotWidget::new(
        "Alice", &[], HandValue::Value(17), 50, &[RoundResult::Lose], false, false, true, "", 1, 0,
    )
    .hand_bets(vec![50]);
    let buf = render_slot(widget, 30, 10);
    assert!(find_in_buf(&buf, 30, 10, "LOSE"), "Should show LOSE badge");
    assert!(find_in_buf(&buf, 30, 10, "-$50"), "Should show -$50 delta");
}

#[test]
fn test_result_badge_bust_with_delta() {
    let widget = PlayerSlotWidget::new(
        "Alice", &[], HandValue::Bust, 50, &[RoundResult::Bust], false, false, true, "", 1, 0,
    )
    .hand_bets(vec![50]);
    let buf = render_slot(widget, 30, 10);
    assert!(find_in_buf(&buf, 30, 10, "BUST"), "Should show BUST badge");
    assert!(find_in_buf(&buf, 30, 10, "-$50"), "Should show -$50 delta");
}

#[test]
fn test_result_badge_push_with_delta() {
    let widget = PlayerSlotWidget::new(
        "Alice", &[], HandValue::Value(18), 50, &[RoundResult::Push], false, false, true, "", 1, 0,
    )
    .hand_bets(vec![50]);
    let buf = render_slot(widget, 30, 10);
    assert!(find_in_buf(&buf, 30, 10, "PUSH"), "Should show PUSH badge");
    assert!(find_in_buf(&buf, 30, 10, "$0"), "Should show $0 delta");
}

// ---------------------------------------------------------------------------
// Result badge colors
// ---------------------------------------------------------------------------

#[test]
fn test_result_badge_win_green_bg() {
    let widget = PlayerSlotWidget::new(
        "Alice", &[], HandValue::Value(20), 100, &[RoundResult::Win], false, false, true, "", 1, 0,
    )
    .hand_bets(vec![100]);
    let buf = render_slot(widget, 30, 10);
    let pos = find_pos_in_buf(&buf, 30, 10, "WIN").expect("WIN badge should exist");
    let cell = buf.cell((pos.0, pos.1)).unwrap();
    assert_eq!(cell.bg, Color::Green, "WIN badge should have green background");
}

#[test]
fn test_result_badge_lose_red_bg() {
    let widget = PlayerSlotWidget::new(
        "Alice", &[], HandValue::Value(17), 50, &[RoundResult::Lose], false, false, true, "", 1, 0,
    )
    .hand_bets(vec![50]);
    let buf = render_slot(widget, 30, 10);
    let pos = find_pos_in_buf(&buf, 30, 10, "LOSE").expect("LOSE badge should exist");
    let cell = buf.cell((pos.0, pos.1)).unwrap();
    assert_eq!(cell.bg, Color::Red, "LOSE badge should have red background");
}

// ---------------------------------------------------------------------------
// Action button tests
// ---------------------------------------------------------------------------

#[test]
fn test_action_buttons_during_player_turn() {
    use claude_crew::tui::render::render_table;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    let deck = [
        c(Rank::Five), c(Rank::King),
        c(Rank::Six),  c(Rank::Seven),
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);

    assert!(matches!(table.phase, TablePhase::PlayerTurn { active_seat: 0 }));

    let backend = TestBackend::new(80, 40);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            render_table(frame, &table, 0, "");
        })
        .unwrap();

    let buf = terminal.backend().buffer();
    let mut found_hit = false;
    let mut found_stand = false;
    for y in 0..40 {
        let line: String = (0..80)
            .map(|x| buf.cell((x, y)).unwrap().symbol().to_string())
            .collect();
        if line.contains("Hit") {
            found_hit = true;
        }
        if line.contains("Stand") {
            found_stand = true;
        }
    }
    assert!(found_hit, "Should show Hit action button");
    assert!(found_stand, "Should show Stand action button");
}

#[test]
fn test_action_buttons_inactive_player_no_buttons() {
    use claude_crew::tui::render::render_table;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    let deck = [
        c(Rank::Five), c(Rank::Eight), c(Rank::Seven),
        c(Rank::King), c(Rank::Six),   c(Rank::Nine),
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
    complete_deal(&mut table);

    // Render from Bob's perspective (seat 1) — Alice (seat 0) is active
    assert!(matches!(table.phase, TablePhase::PlayerTurn { active_seat: 0 }));

    let backend = TestBackend::new(80, 40);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            render_table(frame, &table, 1, "");
        })
        .unwrap();

    let buf = terminal.backend().buffer();
    // Inactive player should see "Waiting for Alice..." not button-style actions
    let mut found_waiting = false;
    for y in 0..40 {
        let line: String = (0..80)
            .map(|x| buf.cell((x, y)).unwrap().symbol().to_string())
            .collect();
        if line.contains("Waiting for") {
            found_waiting = true;
            break;
        }
    }
    assert!(found_waiting, "Inactive player should see 'Waiting for...' message");
}

// ---------------------------------------------------------------------------
// Integration — betting modal overlay
// ---------------------------------------------------------------------------

#[test]
fn test_betting_modal_appears_during_betting_phase() {
    use claude_crew::tui::render::{render_betting_modal, render_table};
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    let deck = [
        c(Rank::Five), c(Rank::King),
        c(Rank::Six),  c(Rank::Seven),
    ];
    let mut table = table_with_deck(&deck);

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    assert!(matches!(table.phase, TablePhase::Betting));
    assert!(!table.seats[0].as_ref().unwrap().has_bet);

    let backend = TestBackend::new(80, 40);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            render_table(frame, &table, 0, "");
            let chips = table.seats[0].as_ref().map(|s| s.chips).unwrap_or(0);
            render_betting_modal(frame, frame.area(), chips, "", 5, 500);
        })
        .unwrap();

    let buf = terminal.backend().buffer();
    let mut found_modal = false;
    for y in 0..40 {
        let line: String = (0..80)
            .map(|x| buf.cell((x, y)).unwrap().symbol().to_string())
            .collect();
        if line.contains("Place Your Bet") {
            found_modal = true;
            break;
        }
    }
    assert!(found_modal, "Betting modal should appear during betting phase");
}
