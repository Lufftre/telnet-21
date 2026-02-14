use claude_crew::game::card::{Card, Deck, Rank, Suit};
use claude_crew::game::actions::{process_action, PlayerAction};
use claude_crew::game::state::{GamePhase, GameState, RoundResult};
use claude_crew::game::player::PlayerState;
use rand::SeedableRng;

fn c(rank: Rank) -> Card {
    Card::new(Suit::Spades, rank)
}

/// Build a betting-phase game state with a deterministic deck.
/// `draw_order` lists cards in the order they will be drawn.
/// Pads with filler cards to avoid the < 15 reshuffle threshold.
fn betting_state(chips: u32, draw_order: &[Card]) -> GameState {
    let filler = Card::new(Suit::Hearts, Rank::Two);
    let mut cards = vec![filler; 15]; // padding so remaining >= 15
    let mut draw_cards = draw_order.to_vec();
    draw_cards.reverse(); // pop() draws from end
    cards.extend(draw_cards);
    GameState {
        phase: GamePhase::Betting,
        player: PlayerState::new(chips),
        dealer_hand: claude_crew::game::hand::Hand::new(),
        deck: Deck::from_cards(cards),
        results: Vec::new(),
        message: None,
    }
}

fn test_rng() -> rand::rngs::SmallRng {
    rand::rngs::SmallRng::seed_from_u64(0)
}

/// Full round: player stands with 19, dealer has 17 → player wins.
#[test]
fn test_full_round_player_wins() {
    // Deal: p1=K, d1=10, p2=9, d2=7 → player K+9=19, dealer 10+7=17
    let deck = [c(Rank::King), c(Rank::Ten), c(Rank::Nine), c(Rank::Seven)];
    let state = betting_state(1000, &deck);
    let mut rng = test_rng();

    let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
    assert_eq!(state.phase, GamePhase::PlayerTurn);

    let state = process_action(state, PlayerAction::Stand, &mut rng).unwrap();
    assert_eq!(state.phase, GamePhase::Resolution);
    assert_eq!(state.results, vec![RoundResult::Win]);
    // 1000 - 100 (bet) + 200 (bet + winnings) = 1100
    assert_eq!(state.player.chips, 1100);
}

/// Full round: player hits and busts.
#[test]
fn test_full_round_player_busts() {
    // Deal: p1=K, d1=9, p2=Q, d2=8 → player K+Q=20; hit draws 5 → 25 bust
    let deck = [
        c(Rank::King),
        c(Rank::Nine),
        c(Rank::Queen),
        c(Rank::Eight),
        c(Rank::Five),
    ];
    let state = betting_state(1000, &deck);
    let mut rng = test_rng();

    let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
    let state = process_action(state, PlayerAction::Hit, &mut rng).unwrap();

    assert_eq!(state.phase, GamePhase::Resolution);
    assert_eq!(state.results, vec![RoundResult::Bust]);
    assert_eq!(state.player.chips, 900);
}

/// Full round: natural blackjack pays 3:2.
#[test]
fn test_full_round_natural_blackjack() {
    // Deal: p1=A, d1=7, p2=K, d2=9 → player A+K=blackjack, dealer 7+9=16
    let deck = [c(Rank::Ace), c(Rank::Seven), c(Rank::King), c(Rank::Nine)];
    let state = betting_state(1000, &deck);
    let mut rng = test_rng();

    let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
    assert_eq!(state.phase, GamePhase::Resolution);
    assert_eq!(state.results, vec![RoundResult::Blackjack]);
    // 1000 - 100 + 100 (bet back) + 150 (3:2) = 1150
    assert_eq!(state.player.chips, 1150);
}

/// Full round: push — same value, bet returned.
#[test]
fn test_full_round_push() {
    // Deal: p1=K, d1=K, p2=8, d2=8 → both 18
    let deck = [c(Rank::King), c(Rank::King), c(Rank::Eight), c(Rank::Eight)];
    let state = betting_state(1000, &deck);
    let mut rng = test_rng();

    let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
    let state = process_action(state, PlayerAction::Stand, &mut rng).unwrap();

    assert_eq!(state.phase, GamePhase::Resolution);
    assert_eq!(state.results, vec![RoundResult::Push]);
    assert_eq!(state.player.chips, 1000);
}

/// Full round: double down and win.
#[test]
fn test_full_round_double_down_win() {
    // Deal: p1=5, d1=9, p2=6, d2=7 → player 5+6=11, dealer 9+7=16
    // Double draws K → 5+6+K=21; dealer draws K → 9+7+K=26 bust
    let deck = [
        c(Rank::Five),
        c(Rank::Nine),
        c(Rank::Six),
        c(Rank::Seven),
        c(Rank::King), // double down card
        c(Rank::King), // dealer draws → bust
    ];
    let state = betting_state(1000, &deck);
    let mut rng = test_rng();

    let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
    assert_eq!(state.player.chips, 900);

    let state = process_action(state, PlayerAction::DoubleDown, &mut rng).unwrap();
    assert_eq!(state.phase, GamePhase::Resolution);
    assert_eq!(state.results, vec![RoundResult::Win]);
    // 900 - 100 (extra) = 800, win pays 200*2 = 400 → 800 + 400 = 1200
    assert_eq!(state.player.chips, 1200);
}

/// Full round: split with both hands winning.
#[test]
fn test_full_round_split() {
    // Deal: p1=8, d1=K, p2=8, d2=7 → pair of 8s, dealer K+7=17
    // Split: hand1 gets K (8+K=18), hand2 gets 2 (8+2=10)
    // Hand1: stand (18 vs 17 → win)
    // Hand2: hit draws K → 20, stand (20 vs 17 → win)
    let deck = [
        c(Rank::Eight),
        c(Rank::King),
        c(Rank::Eight),
        c(Rank::Seven),
        c(Rank::King), // split card for hand1: 8+K=18
        c(Rank::Two),  // split card for hand2: 8+2=10
        c(Rank::King), // hand2 hits: 10+K=20
    ];
    let state = betting_state(1000, &deck);
    let mut rng = test_rng();

    let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
    assert_eq!(state.player.chips, 900);

    let state = process_action(state, PlayerAction::Split, &mut rng).unwrap();
    assert_eq!(state.player.hands.len(), 2);
    assert_eq!(state.player.chips, 800);

    // Stand on hand1 (18)
    let state = process_action(state, PlayerAction::Stand, &mut rng).unwrap();
    assert_eq!(state.phase, GamePhase::PlayerTurn);

    // Hit hand2 → 20
    let state = process_action(state, PlayerAction::Hit, &mut rng).unwrap();
    assert_eq!(state.phase, GamePhase::PlayerTurn);

    // Stand on hand2
    let state = process_action(state, PlayerAction::Stand, &mut rng).unwrap();
    assert_eq!(state.phase, GamePhase::Resolution);

    assert_eq!(state.results, vec![RoundResult::Win, RoundResult::Win]);
    // 800 + 200 (hand1) + 200 (hand2) = 1200
    assert_eq!(state.player.chips, 1200);
}

/// Multiple rounds: verify chip tracking across rounds.
#[test]
fn test_multiple_rounds_chip_tracking() {
    // Round 1: player 19 vs dealer 17 → win (+100)
    // Round 2: player 17 vs dealer 20 → lose (-50)
    // Net: 1000 + 100 - 50 = 1050
    let deck = [
        // Round 1: p1=K, d1=10, p2=9, d2=7
        c(Rank::King),
        c(Rank::Ten),
        c(Rank::Nine),
        c(Rank::Seven),
        // Round 2: p1=K, d1=K, p2=7, d2=Q
        c(Rank::King),
        c(Rank::King),
        c(Rank::Seven),
        c(Rank::Queen),
    ];
    let state = betting_state(1000, &deck);
    let mut rng = test_rng();

    // Round 1
    let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
    let state = process_action(state, PlayerAction::Stand, &mut rng).unwrap();
    assert_eq!(state.phase, GamePhase::Resolution);
    assert_eq!(state.player.chips, 1100);

    // New round
    let state = process_action(state, PlayerAction::NewRound, &mut rng).unwrap();
    assert_eq!(state.phase, GamePhase::Betting);

    // Round 2
    let state = process_action(state, PlayerAction::PlaceBet(50), &mut rng).unwrap();
    let state = process_action(state, PlayerAction::Stand, &mut rng).unwrap();
    assert_eq!(state.phase, GamePhase::Resolution);
    assert_eq!(state.results, vec![RoundResult::Lose]);
    assert_eq!(state.player.chips, 1050);
}

/// Verify deck reshuffles when cards run low.
#[test]
fn test_deck_reshuffles_when_low() {
    // Start with exactly 14 cards — NO padding (below 15 threshold)
    let small_deck: Vec<Card> = (0..14).map(|_| c(Rank::Five)).collect();
    let mut cards = small_deck;
    cards.reverse();
    let state = GameState {
        phase: GamePhase::Betting,
        player: PlayerState::new(1000),
        dealer_hand: claude_crew::game::hand::Hand::new(),
        deck: Deck::from_cards(cards),
        results: Vec::new(),
        message: None,
    };
    let mut rng = test_rng();

    // PlaceBet triggers reshuffle since 14 < 15
    let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();

    // After reshuffle (52 cards) - 4 dealt = 48
    assert_eq!(state.deck.remaining(), 48);
}
