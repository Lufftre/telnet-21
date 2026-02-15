use claude_crew::game::card::{Card, Deck, Rank, Suit};
use claude_crew::game::hand::Hand;
use claude_crew::game::table::{
    complete_deal, complete_dealer_turn, join_table, process_table_action, TableAction,
    TablePhase, TableState,
};
use claude_crew::tui::input::{map_to_table_command, InputResult, KeyEvent};
use rand::SeedableRng;

fn c(rank: Rank) -> Card {
    Card::new(Suit::Spades, rank)
}

fn test_rng() -> rand::rngs::SmallRng {
    rand::rngs::SmallRng::seed_from_u64(42)
}

/// Create a table with a deterministic deck.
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
// Quit always works
// ---------------------------------------------------------------------------

#[test]
fn test_table_cmd_quit_always_works() {
    let q = KeyEvent::Char('q');

    // WaitingForPlayers
    let table = TableState::new();
    assert_eq!(
        map_to_table_command(&q, &table, 0, ""),
        Some(InputResult::Quit)
    );

    // Betting
    let mut table = TableState::new();
    join_table(&mut table, "Alice".into(), 1000).unwrap();
    assert_eq!(
        map_to_table_command(&q, &table, 0, ""),
        Some(InputResult::Quit)
    );

    // Resolution
    let deck = [c(Rank::King), c(Rank::King), c(Rank::Nine), c(Rank::Eight)];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();
    join_table(&mut table, "Alice".into(), 1000).unwrap();
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);
    process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();
    complete_dealer_turn(&mut table);
    assert_eq!(table.phase, TablePhase::Resolution);
    assert_eq!(
        map_to_table_command(&q, &table, 0, ""),
        Some(InputResult::Quit)
    );
}

// ---------------------------------------------------------------------------
// Betting phase input
// ---------------------------------------------------------------------------

#[test]
fn test_table_cmd_bet_digit_during_betting() {
    let mut table = TableState::new();
    join_table(&mut table, "Alice".into(), 1000).unwrap();

    let result = map_to_table_command(&KeyEvent::Char('5'), &table, 0, "");
    assert_eq!(result, Some(InputResult::BetDigit('5')));
}

#[test]
fn test_table_cmd_no_bet_after_already_bet() {
    let deck = [
        c(Rank::Five), c(Rank::Eight), c(Rank::King),
        c(Rank::Six),  c(Rank::Nine),  c(Rank::Seven),
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    // Alice bets, waiting for Bob
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    assert_eq!(table.phase, TablePhase::Betting);

    // Alice tries to input more digits — should be ignored (she already bet)
    let result = map_to_table_command(&KeyEvent::Char('5'), &table, 0, "");
    assert_eq!(result, None);
}

#[test]
fn test_table_cmd_bet_enter_with_valid_amount() {
    let mut table = TableState::new();
    join_table(&mut table, "Alice".into(), 1000).unwrap();

    let result = map_to_table_command(&KeyEvent::Enter, &table, 0, "100");
    assert_eq!(
        result,
        Some(InputResult::TableAction(TableAction::PlaceBet(100)))
    );
}

#[test]
fn test_table_cmd_bet_enter_empty_ignored() {
    let mut table = TableState::new();
    join_table(&mut table, "Alice".into(), 1000).unwrap();

    let result = map_to_table_command(&KeyEvent::Enter, &table, 0, "");
    assert_eq!(result, None);
}

// ---------------------------------------------------------------------------
// PlayerTurn input
// ---------------------------------------------------------------------------

#[test]
fn test_table_cmd_hit_only_on_own_turn() {
    let deck = [
        c(Rank::Five), c(Rank::Eight), c(Rank::King),
        c(Rank::Six),  c(Rank::Nine),  c(Rank::Seven),
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
    complete_deal(&mut table);

    // It's seat 0's turn
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 0 }
    ));

    // Seat 0 presses 'h' → Hit
    let result = map_to_table_command(&KeyEvent::Char('h'), &table, 0, "");
    assert_eq!(
        result,
        Some(InputResult::TableAction(TableAction::Hit))
    );
}

#[test]
fn test_table_cmd_no_action_on_others_turn() {
    let deck = [
        c(Rank::Five), c(Rank::Eight), c(Rank::King),
        c(Rank::Six),  c(Rank::Nine),  c(Rank::Seven),
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
    complete_deal(&mut table);

    // It's seat 0's turn. Bob (seat 1) presses 'h' — should be ignored
    let result = map_to_table_command(&KeyEvent::Char('h'), &table, 1, "");
    assert_eq!(result, None);
}

// ---------------------------------------------------------------------------
// Resolution input
// ---------------------------------------------------------------------------

#[test]
fn test_table_cmd_ready_during_resolution() {
    let deck = [c(Rank::King), c(Rank::King), c(Rank::Nine), c(Rank::Eight)];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);
    process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();
    complete_dealer_turn(&mut table);

    assert_eq!(table.phase, TablePhase::Resolution);

    let result = map_to_table_command(&KeyEvent::Enter, &table, 0, "");
    assert_eq!(
        result,
        Some(InputResult::TableAction(TableAction::ReadyForNextRound))
    );

    // Space also works
    let result = map_to_table_command(&KeyEvent::Char(' '), &table, 0, "");
    assert_eq!(
        result,
        Some(InputResult::TableAction(TableAction::ReadyForNextRound))
    );
}

// ---------------------------------------------------------------------------
// WaitingForPlayers — no game actions
// ---------------------------------------------------------------------------

#[test]
fn test_table_cmd_no_input_during_waiting() {
    let table = TableState::new();

    // Only quit should work
    assert_eq!(
        map_to_table_command(&KeyEvent::Char('h'), &table, 0, ""),
        None
    );
    assert_eq!(
        map_to_table_command(&KeyEvent::Enter, &table, 0, ""),
        None
    );
    assert_eq!(
        map_to_table_command(&KeyEvent::Char('5'), &table, 0, ""),
        None
    );
}
