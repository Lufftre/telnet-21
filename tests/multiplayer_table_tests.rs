use claude_crew::game::card::{Card, Deck, Rank, Suit};
use claude_crew::game::hand::Hand;
use claude_crew::game::state::RoundResult;
use claude_crew::game::table::{
    complete_deal, complete_dealer_turn, join_table, leave_table, process_table_action,
    TableAction, TablePhase, TableState,
};
use rand::SeedableRng;

fn c(rank: Rank) -> Card {
    Card::new(Suit::Spades, rank)
}

fn test_rng() -> rand::rngs::SmallRng {
    rand::rngs::SmallRng::seed_from_u64(42)
}

/// Create a table with a deterministic deck.
/// `draw_order` lists cards in the order they will be drawn.
fn table_with_deck(draw_order: &[Card]) -> TableState {
    let filler = Card::new(Suit::Hearts, Rank::Two);
    let mut cards = vec![filler; 15]; // padding to avoid reshuffle
    let mut draw_cards: Vec<Card> = draw_order.to_vec();
    draw_cards.reverse(); // pop() draws from end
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
// Two-player full round
// ---------------------------------------------------------------------------

#[test]
fn test_two_player_full_round() {
    // Deal order for 2 players: p0, p1, dealer, p0, p1, dealer
    // P0: K+9=19, P1: 8+7=15, Dealer: 10+6=16
    // P0 stands (19), P1 stands (15), dealer draws 3→19
    let deck = [
        c(Rank::King),  // p0 card 1
        c(Rank::Eight), // p1 card 1
        c(Rank::Ten),   // dealer card 1
        c(Rank::Nine),  // p0 card 2
        c(Rank::Seven), // p1 card 2
        c(Rank::Six),   // dealer card 2
        c(Rank::Three), // dealer draws → 16+3=19
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    // Both bet
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
    complete_deal(&mut table);

    // P0 turn
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 0 }
    ));
    process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();

    // P1 turn
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 1 }
    ));
    process_table_action(&mut table, 1, TableAction::Stand, &mut rng).unwrap();

    // Dealer turn → Resolution
    assert_eq!(table.phase, TablePhase::DealerTurn);
    complete_dealer_turn(&mut table);
    assert_eq!(table.phase, TablePhase::Resolution);

    let alice = table.seats[0].as_ref().unwrap();
    let bob = table.seats[1].as_ref().unwrap();

    // Dealer: 10+6+3=19, Alice: K+9=19 → Push, Bob: 8+7=15 → Lose
    assert_eq!(alice.results, vec![RoundResult::Push]);
    assert_eq!(bob.results, vec![RoundResult::Lose]);

    // Alice: 1000 - 100 + 100 (push) = 1000
    assert_eq!(alice.chips, 1000);
    // Bob: 1000 - 50 + 0 (lose) = 950
    assert_eq!(bob.chips, 950);
}

// ---------------------------------------------------------------------------
// Three-player turn order
// ---------------------------------------------------------------------------

#[test]
fn test_three_player_turn_order() {
    // 3 players with non-bust hands, verify turn order 0→1→2→dealer
    let deck = [
        c(Rank::Five),  // p0 card 1
        c(Rank::Six),   // p1 card 1
        c(Rank::Seven), // p2 card 1
        c(Rank::King),  // dealer card 1
        c(Rank::Four),  // p0 card 2
        c(Rank::Three), // p1 card 2
        c(Rank::Two),   // p2 card 2
        c(Rank::Eight), // dealer card 2
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();
    join_table(&mut table, "Carol".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(10), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(10), &mut rng).unwrap();
    process_table_action(&mut table, 2, TableAction::PlaceBet(10), &mut rng).unwrap();
    complete_deal(&mut table);

    // Seat 0's turn
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 0 }
    ));
    process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();

    // Seat 1's turn
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 1 }
    ));
    process_table_action(&mut table, 1, TableAction::Stand, &mut rng).unwrap();

    // Seat 2's turn
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 2 }
    ));
    process_table_action(&mut table, 2, TableAction::Stand, &mut rng).unwrap();

    // After all stand → dealer turn → resolution
    assert_eq!(table.phase, TablePhase::DealerTurn);
    complete_dealer_turn(&mut table);
    assert_eq!(table.phase, TablePhase::Resolution);
}

// ---------------------------------------------------------------------------
// Player bust advances turn
// ---------------------------------------------------------------------------

#[test]
fn test_player_bust_advances_to_next() {
    // P0: K+Q=20 → hits 5 → 25 bust → advances to P1
    // P1: 8+9=17, Dealer: 7+6=13
    let deck = [
        c(Rank::King),  // p0 card 1
        c(Rank::Eight), // p1 card 1
        c(Rank::Seven), // dealer card 1
        c(Rank::Queen), // p0 card 2
        c(Rank::Nine),  // p1 card 2
        c(Rank::Six),   // dealer card 2
        c(Rank::Five),  // p0 hits → bust
        c(Rank::King),  // dealer draws → 13+10=23 bust
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);

    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 0 }
    ));

    // Alice hits and busts
    process_table_action(&mut table, 0, TableAction::Hit, &mut rng).unwrap();

    // Turn should advance to Bob
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 1 }
    ));
}

// ---------------------------------------------------------------------------
// Player hits 21 auto-advances
// ---------------------------------------------------------------------------

#[test]
fn test_player_21_auto_advances() {
    // P0: 5+6=11, hits K → 21, auto-stand → advances to P1
    // P1: 8+9=17, Dealer: 7+King=17
    let deck = [
        c(Rank::Five),  // p0 card 1
        c(Rank::Eight), // p1 card 1
        c(Rank::Seven), // dealer card 1
        c(Rank::Six),   // p0 card 2
        c(Rank::Nine),  // p1 card 2
        c(Rank::King),  // dealer card 2
        c(Rank::King),  // p0 hits → 5+6+10=21
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);

    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 0 }
    ));

    process_table_action(&mut table, 0, TableAction::Hit, &mut rng).unwrap();

    // Auto-stand on 21, should advance to Bob
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 1 }
    ));
}

// ---------------------------------------------------------------------------
// All players bust skips dealer
// ---------------------------------------------------------------------------

#[test]
fn test_all_players_bust_skips_dealer() {
    // P0: K+Q=20 hits 5→bust, P1: K+J=20 hits 5→bust
    // Dealer: 7+6=13 — should NOT draw since all bust
    let deck = [
        c(Rank::King),  // p0 card 1
        c(Rank::King),  // p1 card 1
        c(Rank::Seven), // dealer card 1
        c(Rank::Queen), // p0 card 2
        c(Rank::Jack),  // p1 card 2
        c(Rank::Six),   // dealer card 2
        c(Rank::Five),  // p0 hits → bust
        c(Rank::Five),  // p1 hits → bust
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);

    // P0 busts
    process_table_action(&mut table, 0, TableAction::Hit, &mut rng).unwrap();
    // P1 busts
    process_table_action(&mut table, 1, TableAction::Hit, &mut rng).unwrap();

    assert_eq!(table.phase, TablePhase::Resolution);

    // Dealer should still have only 2 cards (didn't draw)
    assert_eq!(table.dealer_hand.len(), 2);

    let alice = table.seats[0].as_ref().unwrap();
    let bob = table.seats[1].as_ref().unwrap();
    assert_eq!(alice.results, vec![RoundResult::Bust]);
    assert_eq!(bob.results, vec![RoundResult::Bust]);
}

// ---------------------------------------------------------------------------
// Mixed results with correct payouts
// ---------------------------------------------------------------------------

#[test]
fn test_mixed_results_correct_payouts() {
    // P0: K+9=19 (stand), P1: 5+6=11 (stand), P2: K+Q=20 (stand)
    // Dealer: 10+9=19
    // P0: 19 vs 19 → Push, P1: 11 vs 19 → Lose, P2: 20 vs 19 → Win
    let deck = [
        c(Rank::King),  // p0 card 1
        c(Rank::Five),  // p1 card 1
        c(Rank::King),  // p2 card 1
        c(Rank::Ten),   // dealer card 1
        c(Rank::Nine),  // p0 card 2
        c(Rank::Six),   // p1 card 2
        c(Rank::Queen), // p2 card 2
        c(Rank::Nine),  // dealer card 2
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();
    join_table(&mut table, "Carol".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(200), &mut rng).unwrap();
    process_table_action(&mut table, 2, TableAction::PlaceBet(50), &mut rng).unwrap();
    complete_deal(&mut table);

    process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::Stand, &mut rng).unwrap();
    process_table_action(&mut table, 2, TableAction::Stand, &mut rng).unwrap();

    complete_dealer_turn(&mut table);
    assert_eq!(table.phase, TablePhase::Resolution);

    let alice = table.seats[0].as_ref().unwrap();
    let bob = table.seats[1].as_ref().unwrap();
    let carol = table.seats[2].as_ref().unwrap();

    assert_eq!(alice.results, vec![RoundResult::Push]);
    assert_eq!(bob.results, vec![RoundResult::Lose]);
    assert_eq!(carol.results, vec![RoundResult::Win]);

    // Alice: 1000 - 100 + 100 = 1000
    assert_eq!(alice.chips, 1000);
    // Bob: 1000 - 200 + 0 = 800
    assert_eq!(bob.chips, 800);
    // Carol: 1000 - 50 + 100 = 1050
    assert_eq!(carol.chips, 1050);
}

// ---------------------------------------------------------------------------
// Multi-round chip tracking
// ---------------------------------------------------------------------------

#[test]
fn test_multi_round_chip_tracking() {
    // Round 1: P0: K+9=19 stands, P1: 8+9=17 stands, Dealer: K+8=18
    // P0 wins (19>18), P1 loses (17<18)
    // Round 2: same players bet again with updated chips
    let deck = [
        // Round 1
        c(Rank::King),  // p0 card 1
        c(Rank::Eight), // p1 card 1
        c(Rank::King),  // dealer card 1
        c(Rank::Nine),  // p0 card 2
        c(Rank::Nine),  // p1 card 2
        c(Rank::Eight), // dealer card 2
        // Round 2
        c(Rank::King),  // p0 card 1
        c(Rank::King),  // p1 card 1
        c(Rank::Five),  // dealer card 1
        c(Rank::Eight), // p0 card 2
        c(Rank::Seven), // p1 card 2
        c(Rank::Six),   // dealer card 2
        c(Rank::King),  // dealer draws → 5+6+10=21
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    // --- Round 1 ---
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);

    process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::Stand, &mut rng).unwrap();

    complete_dealer_turn(&mut table);
    assert_eq!(table.phase, TablePhase::Resolution);
    assert_eq!(table.seats[0].as_ref().unwrap().chips, 1100); // won
    assert_eq!(table.seats[1].as_ref().unwrap().chips, 900); // lost

    // Both ready for next round
    process_table_action(&mut table, 0, TableAction::ReadyForNextRound, &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::ReadyForNextRound, &mut rng).unwrap();

    assert_eq!(table.phase, TablePhase::Betting);

    // --- Round 2 ---
    process_table_action(&mut table, 0, TableAction::PlaceBet(200), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
    complete_deal(&mut table);

    process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::Stand, &mut rng).unwrap();

    complete_dealer_turn(&mut table);
    assert_eq!(table.phase, TablePhase::Resolution);

    // Dealer: 5+6+K=21, P0: K+8=18 → Lose, P1: K+7=17 → Lose
    assert_eq!(table.seats[0].as_ref().unwrap().chips, 900); // 1100-200
    assert_eq!(table.seats[1].as_ref().unwrap().chips, 850); // 900-50
}

// ---------------------------------------------------------------------------
// Split within multiplayer
// ---------------------------------------------------------------------------

#[test]
fn test_split_within_multiplayer_turn() {
    // P0: 8+8 pair → splits. P1: K+9=19
    // Deal: p0, p1, dealer, p0, p1, dealer
    // Split cards: hand1 gets 5 (8+5=13), hand2 gets 6 (8+6=14)
    let deck = [
        c(Rank::Eight), // p0 card 1
        c(Rank::King),  // p1 card 1
        c(Rank::King),  // dealer card 1
        c(Rank::Eight), // p0 card 2
        c(Rank::Nine),  // p1 card 2
        c(Rank::Seven), // dealer card 2
        c(Rank::Five),  // split: hand1 gets 8+5=13
        c(Rank::Six),   // split: hand2 gets 8+6=14
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
    complete_deal(&mut table);

    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 0 }
    ));

    // Alice splits
    process_table_action(&mut table, 0, TableAction::Split, &mut rng).unwrap();
    let alice = table.seats[0].as_ref().unwrap();
    assert_eq!(alice.hands.len(), 2);
    assert_eq!(alice.chips, 800); // 1000 - 100 - 100

    // Still Alice's turn (hand 1)
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 0 }
    ));

    // Stand on hand 1
    process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();

    // Still Alice's turn (hand 2)
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 0 }
    ));

    // Stand on hand 2
    process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();

    // Now Bob's turn
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 1 }
    ));
}

// ---------------------------------------------------------------------------
// Double down in multiplayer
// ---------------------------------------------------------------------------

#[test]
fn test_double_down_in_multiplayer() {
    // P0: 5+6=11 doubles → draws K=21. P1: 8+9=17
    // Dealer: 7+King=17
    let deck = [
        c(Rank::Five),  // p0 card 1
        c(Rank::Eight), // p1 card 1
        c(Rank::Seven), // dealer card 1
        c(Rank::Six),   // p0 card 2
        c(Rank::Nine),  // p1 card 2
        c(Rank::King),  // dealer card 2
        c(Rank::King),  // p0 double down → 5+6+K=21
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);

    // Alice doubles
    process_table_action(&mut table, 0, TableAction::DoubleDown, &mut rng).unwrap();

    // Should auto-advance to Bob
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 1 }
    ));

    let alice = table.seats[0].as_ref().unwrap();
    assert_eq!(alice.hands[0].bet, 200); // doubled
    assert_eq!(alice.chips, 800); // 1000 - 100 - 100
}

// ---------------------------------------------------------------------------
// Multiple blackjacks same round
// ---------------------------------------------------------------------------

#[test]
fn test_multiple_blackjacks_same_round() {
    // P0: A+K=BJ, P1: A+Q=BJ, Dealer: 7+9=16
    let deck = [
        c(Rank::Ace),   // p0 card 1
        c(Rank::Ace),   // p1 card 1
        c(Rank::Seven), // dealer card 1
        c(Rank::King),  // p0 card 2
        c(Rank::Queen), // p1 card 2
        c(Rank::Nine),  // dealer card 2
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);

    // Both blackjacks → auto-resolve
    assert_eq!(table.phase, TablePhase::Resolution);

    let alice = table.seats[0].as_ref().unwrap();
    let bob = table.seats[1].as_ref().unwrap();

    assert_eq!(alice.results, vec![RoundResult::Blackjack]);
    assert_eq!(bob.results, vec![RoundResult::Blackjack]);

    // Each: 1000 - 100 + 100 + 150 = 1150
    assert_eq!(alice.chips, 1150);
    assert_eq!(bob.chips, 1150);
}

// ---------------------------------------------------------------------------
// Dealer blackjack auto-resolves all
// ---------------------------------------------------------------------------

#[test]
fn test_dealer_blackjack_all_resolve() {
    // P0: 5+6=11, P1: 8+9=17, Dealer: A+K=BJ
    let deck = [
        c(Rank::Five),  // p0 card 1
        c(Rank::Eight), // p1 card 1
        c(Rank::Ace),   // dealer card 1
        c(Rank::Six),   // p0 card 2
        c(Rank::Nine),  // p1 card 2
        c(Rank::King),  // dealer card 2
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);

    // Dealer BJ → skip player turns, straight to resolution
    assert_eq!(table.phase, TablePhase::Resolution);

    let alice = table.seats[0].as_ref().unwrap();
    let bob = table.seats[1].as_ref().unwrap();

    assert_eq!(alice.results, vec![RoundResult::Lose]);
    assert_eq!(bob.results, vec![RoundResult::Lose]);
}

// ---------------------------------------------------------------------------
// Join mid-round
// ---------------------------------------------------------------------------

#[test]
fn test_join_during_player_turn_not_in_round() {
    let deck = [
        c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven),
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);

    assert!(matches!(table.phase, TablePhase::PlayerTurn { .. }));

    // Bob joins mid-round
    let seat = join_table(&mut table, "Bob".into(), 1000).unwrap();
    let bob = table.seats[seat].as_ref().unwrap();
    assert!(!bob.in_round);
}

#[test]
fn test_queued_player_joins_next_round() {
    // Alice plays a round. Bob joins mid-round. After round, both go to next round.
    let deck = [
        // Round 1 (single player)
        c(Rank::King), c(Rank::King), c(Rank::Nine), c(Rank::Eight),
        // Round 2 (two players)
        c(Rank::Five),  // p0 card 1
        c(Rank::Eight), // p1 card 1
        c(Rank::King),  // dealer card 1
        c(Rank::Six),   // p0 card 2
        c(Rank::Nine),  // p1 card 2
        c(Rank::Seven), // dealer card 2
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);

    // Bob joins mid-round
    let bob_seat = join_table(&mut table, "Bob".into(), 1000).unwrap();
    assert!(!table.seats[bob_seat].as_ref().unwrap().in_round);

    // Alice stands → dealer turn → resolution
    process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();
    complete_dealer_turn(&mut table);
    assert_eq!(table.phase, TablePhase::Resolution);

    // Alice readies (Bob is not in_round, so only Alice needs to ready)
    process_table_action(&mut table, 0, TableAction::ReadyForNextRound, &mut rng).unwrap();

    // New round — both should be in_round
    assert_eq!(table.phase, TablePhase::Betting);
    assert!(table.seats[0].as_ref().unwrap().in_round);
    assert!(table.seats[bob_seat].as_ref().unwrap().in_round);
}

// ---------------------------------------------------------------------------
// Disconnect scenarios
// ---------------------------------------------------------------------------

#[test]
fn test_disconnect_during_own_turn_advances() {
    let deck = [
        c(Rank::Five),  // p0 card 1
        c(Rank::Eight), // p1 card 1
        c(Rank::King),  // dealer card 1
        c(Rank::Six),   // p0 card 2
        c(Rank::Nine),  // p1 card 2
        c(Rank::Seven), // dealer card 2
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
    complete_deal(&mut table);

    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 0 }
    ));

    // Alice disconnects
    leave_table(&mut table, 0, &mut rng);

    // Bob's turn
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 1 }
    ));
}

#[test]
fn test_disconnect_during_others_turn_no_effect() {
    let deck = [
        c(Rank::Five),  // p0 card 1
        c(Rank::Eight), // p1 card 1
        c(Rank::King),  // dealer card 1
        c(Rank::Six),   // p0 card 2
        c(Rank::Nine),  // p1 card 2
        c(Rank::Seven), // dealer card 2
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
    complete_deal(&mut table);

    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 0 }
    ));

    // Bob disconnects (not his turn)
    leave_table(&mut table, 1, &mut rng);

    // Still Alice's turn — should not be interrupted
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 0 }
    ));
    assert_eq!(table.player_count(), 1);
}

#[test]
fn test_disconnect_last_in_round_resets() {
    let deck = [
        c(Rank::Five),  // p0 card 1
        c(Rank::Eight), // p1 card 1
        c(Rank::King),  // dealer card 1
        c(Rank::Six),   // p0 card 2
        c(Rank::Nine),  // p1 card 2
        c(Rank::Seven), // dealer card 2
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
    complete_deal(&mut table);

    // Both leave
    leave_table(&mut table, 0, &mut rng);
    leave_table(&mut table, 1, &mut rng);

    assert_eq!(table.phase, TablePhase::WaitingForPlayers);
    assert_eq!(table.player_count(), 0);
}

#[test]
fn test_disconnect_during_betting_triggers_deal() {
    let deck = [
        c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven),
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    // Alice bets, waiting for Bob
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    assert_eq!(table.phase, TablePhase::Betting);

    // Bob leaves — Alice was the only one who bet, all bets now placed
    leave_table(&mut table, 1, &mut rng);

    // Should have dealt (stays Dealing until complete)
    assert_eq!(table.phase, TablePhase::Dealing);
    complete_deal(&mut table);
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { .. } | TablePhase::Resolution
    ));
}

// ---------------------------------------------------------------------------
// Five players full round
// ---------------------------------------------------------------------------

#[test]
fn test_five_players_full_round() {
    // All 5 players bet, play, resolve
    let deck = [
        // Card 1 for each player + dealer
        c(Rank::Five),  c(Rank::Six),   c(Rank::Seven), c(Rank::Eight), c(Rank::Nine),
        c(Rank::King),  // dealer card 1
        // Card 2 for each player + dealer
        c(Rank::Four),  c(Rank::Three), c(Rank::Two),   c(Rank::Four),  c(Rank::Three),
        c(Rank::Seven), // dealer card 2 → K+7=17
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    for i in 0..5 {
        join_table(&mut table, format!("P{}", i), 1000).unwrap();
    }

    for i in 0..5 {
        process_table_action(&mut table, i, TableAction::PlaceBet(10), &mut rng).unwrap();
    }
    complete_deal(&mut table);

    // All stand in order
    for i in 0..5 {
        assert!(matches!(
            table.phase,
            TablePhase::PlayerTurn { active_seat } if active_seat == i
        ));
        process_table_action(&mut table, i, TableAction::Stand, &mut rng).unwrap();
    }

    complete_dealer_turn(&mut table);
    assert_eq!(table.phase, TablePhase::Resolution);

    // Verify all players have results
    for i in 0..5 {
        let player = table.seats[i].as_ref().unwrap();
        assert_eq!(player.results.len(), 1);
    }
}

// ---------------------------------------------------------------------------
// Single player backwards compatibility
// ---------------------------------------------------------------------------

#[test]
fn test_single_player_backwards_compat() {
    // Single player plays a full cycle: bet → play → resolve → new round
    let deck = [
        // Round 1
        c(Rank::King), c(Rank::King), c(Rank::Nine), c(Rank::Eight),
    ];
    let mut table = table_with_deck(&deck);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    assert_eq!(table.phase, TablePhase::Betting);

    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);

    // Single player bet → deal immediately
    assert!(matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat: 0 }
    ));

    process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();
    complete_dealer_turn(&mut table);
    assert_eq!(table.phase, TablePhase::Resolution);

    // K+9=19 vs K+8=18 → Win
    let alice = table.seats[0].as_ref().unwrap();
    assert_eq!(alice.results, vec![RoundResult::Win]);
    assert_eq!(alice.chips, 1100);

    // Ready for next round
    process_table_action(&mut table, 0, TableAction::ReadyForNextRound, &mut rng).unwrap();
    assert_eq!(table.phase, TablePhase::Betting);
}
