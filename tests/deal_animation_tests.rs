use claude_crew::game::card::{Card, Deck, Rank, Suit};
use claude_crew::game::hand::Hand;
use claude_crew::game::table::{
    complete_deal, complete_dealer_flip, dealer_draw_one, join_table, process_table_action,
    resolve_round_mp, HitTarget, TableAction, TablePhase, TableState,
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

#[test]
fn test_deal_animation_phase_lifecycle_single_player() {
    // Deal order: P0 card1, Dealer card1, P0 card2, Dealer card2
    let mut table = table_with_deck(&[
        c(Rank::Five),  // P0 card 1
        c(Rank::King),  // Dealer card 1
        c(Rank::Six),   // P0 card 2
        c(Rank::Seven), // Dealer card 2
    ]);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();

    // Before bet: no animation state
    assert_eq!(table.phase, TablePhase::Betting);
    assert!(table.deal_started.is_none());

    // Place bet triggers deal
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();

    // During animation: Dealing phase with timestamp
    assert_eq!(table.phase, TablePhase::Dealing);
    assert!(table.deal_started.is_some());
    // Cards are already dealt atomically
    assert_eq!(table.seats[0].as_ref().unwrap().hands[0].hand.len(), 2);
    assert_eq!(table.dealer_hand.len(), 2);

    // Complete animation
    complete_deal(&mut table);

    // After animation: PlayerTurn, no timestamp
    assert!(matches!(table.phase, TablePhase::PlayerTurn { active_seat: 0 }));
    assert!(table.deal_started.is_none());
}

#[test]
fn test_deal_animation_phase_lifecycle_multi_player() {
    // Deal order: P0, P1, Dealer, P0, P1, Dealer
    let mut table = table_with_deck(&[
        c(Rank::King),  // P0 card 1
        c(Rank::Eight), // P1 card 1
        c(Rank::Ten),   // Dealer card 1
        c(Rank::Nine),  // P0 card 2
        c(Rank::Seven), // P1 card 2
        c(Rank::Six),   // Dealer card 2
    ]);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    join_table(&mut table, "Bob".into(), 1000).unwrap();

    // Both place bets
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    assert_eq!(table.phase, TablePhase::Betting, "still betting until all bets placed");

    process_table_action(&mut table, 1, TableAction::PlaceBet(100), &mut rng).unwrap();

    // Now in Dealing with deal_started
    assert_eq!(table.phase, TablePhase::Dealing);
    assert!(table.deal_started.is_some());

    // Both players have cards
    assert_eq!(table.seats[0].as_ref().unwrap().hands[0].hand.len(), 2);
    assert_eq!(table.seats[1].as_ref().unwrap().hands[0].hand.len(), 2);
    assert_eq!(table.dealer_hand.len(), 2);

    complete_deal(&mut table);

    assert!(matches!(table.phase, TablePhase::PlayerTurn { .. }));
    assert!(table.deal_started.is_none());
}

#[test]
fn test_complete_deal_with_natural_goes_to_resolution() {
    // Deal a blackjack to P0: Ace + Ten
    let mut table = table_with_deck(&[
        c(Rank::Ace),   // P0 card 1
        c(Rank::Five),  // Dealer card 1
        c(Rank::Ten),   // P0 card 2
        c(Rank::Seven), // Dealer card 2
    ]);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();

    assert_eq!(table.phase, TablePhase::Dealing);
    assert!(table.deal_started.is_some());

    complete_deal(&mut table);

    // Player has blackjack, no actions needed → Resolution
    assert_eq!(table.phase, TablePhase::Resolution);
    assert!(table.deal_started.is_none());
}

#[test]
fn test_hit_animation_lifecycle() {
    // Player 5+6=11, hits 2 -> 13
    let mut table = table_with_deck(&[
        c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Eight),
        c(Rank::Two),
    ]);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);

    assert!(!table.is_animating(), "no animation before hit");
    assert!(table.hit_anim.is_none());

    process_table_action(&mut table, 0, TableAction::Hit, &mut rng).unwrap();

    assert!(table.is_animating(), "should be animating after hit");
    let anim = table.hit_anim.as_ref().unwrap();
    assert_eq!(anim.target, HitTarget::Player(0));
    assert_eq!(anim.card_index, 2);
}

#[test]
fn test_dealer_turn_step_by_step_integration() {
    // Player K+9=19 stands. Dealer 7+6=13.
    // Dealer draws from filler (Two's): 13+2=15, 15+2=17, stops.
    let mut table = table_with_deck(&[
        c(Rank::King), c(Rank::Seven),
        c(Rank::Nine), c(Rank::Six),
    ]);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);
    process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();

    // Auto-entered DealerTurn
    assert_eq!(table.phase, TablePhase::DealerTurn);
    assert!(table.flip_anim.is_some(), "flip anim should start");
    assert!(table.is_animating());

    // Complete flip
    complete_dealer_flip(&mut table);
    assert!(table.flip_anim.is_none());

    // Dealer draws until standing
    let mut draw_count = 0;
    while dealer_draw_one(&mut table) {
        assert!(table.hit_anim.is_some());
        assert_eq!(table.hit_anim.as_ref().unwrap().target, HitTarget::Dealer);
        table.hit_anim = None;
        draw_count += 1;
        assert!(draw_count <= 10, "safety: dealer should not draw forever");
    }
    assert!(draw_count > 0, "dealer at 13 should draw at least once");

    // Resolve
    resolve_round_mp(&mut table);
    assert_eq!(table.phase, TablePhase::Resolution);
}

#[test]
fn test_double_down_triggers_dealer_flip() {
    // Single player: 5+6=11, doubles with King=21
    // Dealer: 7+8=15
    let mut table = table_with_deck(&[
        c(Rank::Five), c(Rank::Seven),
        c(Rank::Six),  c(Rank::Eight),
        c(Rank::King),
    ]);
    let mut rng = test_rng();

    join_table(&mut table, "Alice".into(), 1000).unwrap();
    process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
    complete_deal(&mut table);
    process_table_action(&mut table, 0, TableAction::DoubleDown, &mut rng).unwrap();

    // Single player doubled -> auto-advance -> begin_dealer_turn
    assert_eq!(table.phase, TablePhase::DealerTurn);
    assert!(table.hit_anim.is_none(), "begin_dealer_turn clears hit_anim");
    assert!(table.flip_anim.is_some(), "begin_dealer_turn sets flip_anim");
}
