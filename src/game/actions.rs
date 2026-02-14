use crate::game::card::Deck;
use crate::game::error::GameError;
use crate::game::hand::Hand;
use crate::game::player::HandState;
use crate::game::rules::{self, DEALER_STAND_VALUE};
use crate::game::state::{GamePhase, GameState, RoundResult};

/// Actions a player can take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerAction {
    PlaceBet(u32),
    Hit,
    Stand,
    DoubleDown,
    Split,
    NewRound,
}

/// Process a player action, returning the new game state.
///
/// This is a pure function — no I/O, no side effects beyond the returned state.
pub fn process_action(
    mut state: GameState,
    action: PlayerAction,
    rng: &mut impl rand::Rng,
) -> Result<GameState, GameError> {
    if !rules::is_valid_action(&state, &action) {
        return Err(GameError::InvalidAction {
            action,
            phase: state.phase.clone(),
        });
    }

    match action {
        PlayerAction::PlaceBet(amount) => place_bet(state, amount, rng),
        PlayerAction::Hit => hit(&mut state),
        PlayerAction::Stand => stand(&mut state),
        PlayerAction::DoubleDown => double_down(&mut state),
        PlayerAction::Split => split(&mut state, rng),
        PlayerAction::NewRound => new_round(state, rng),
    }
}

/// Place a bet and deal the initial cards.
fn place_bet(
    mut state: GameState,
    amount: u32,
    rng: &mut impl rand::Rng,
) -> Result<GameState, GameError> {
    if amount < 1 {
        return Err(GameError::InvalidBet(amount));
    }
    if amount > state.player.chips {
        return Err(GameError::InsufficientChips {
            have: state.player.chips,
            need: amount,
        });
    }

    // Deduct bet and create hand
    state.player.chips -= amount;
    state.player.hands = vec![HandState::new(amount)];
    state.player.active_hand = 0;
    state.dealer_hand = Hand::new();
    state.results.clear();
    state.phase = GamePhase::Dealing;

    // Re-shuffle if deck is low
    if state.deck.remaining() < 15 {
        state.deck = Deck::new_shuffled(rng);
    }

    // Deal 2 cards to player, 2 to dealer (alternating)
    let p1 = state.deck.draw().ok_or(GameError::DeckEmpty)?;
    let d1 = state.deck.draw().ok_or(GameError::DeckEmpty)?;
    let p2 = state.deck.draw().ok_or(GameError::DeckEmpty)?;
    let d2 = state.deck.draw().ok_or(GameError::DeckEmpty)?;

    state.player.hands[0].hand.push(p1);
    state.player.hands[0].hand.push(p2);
    state.dealer_hand.push(d1);
    state.dealer_hand.push(d2);

    // Check for naturals
    let player_bj = state.player.hands[0].hand.is_blackjack();
    let dealer_bj = state.dealer_hand.is_blackjack();

    if player_bj || dealer_bj {
        // Skip to resolution
        state = resolve_round(state);
        return Ok(state);
    }

    state.phase = GamePhase::PlayerTurn;
    state.message = Some("Your turn! (h)it, (s)tand, (d)ouble, (p)split".to_string());
    Ok(state)
}

/// Player hits — draw a card.
fn hit(state: &mut GameState) -> Result<GameState, GameError> {
    let card = state.deck.draw().ok_or(GameError::DeckEmpty)?;
    let hand = state
        .player
        .active_hand_mut()
        .expect("validated by is_valid_action");
    hand.hand.push(card);

    if hand.hand.is_bust() {
        state.message = Some("Bust!".to_string());
        advance_hand(state);
    } else if hand.hand.value() == crate::game::hand::HandValue::Value(21) {
        // Auto-stand on 21
        let hand = state.player.active_hand_mut().expect("hand exists");
        hand.stood = true;
        state.message = Some("21!".to_string());
        advance_hand(state);
    }

    Ok(state.clone())
}

/// Player stands — move to next hand or dealer turn.
fn stand(state: &mut GameState) -> Result<GameState, GameError> {
    let hand = state
        .player
        .active_hand_mut()
        .expect("validated by is_valid_action");
    hand.stood = true;

    advance_hand(state);
    Ok(state.clone())
}

/// Player doubles down — double the bet, draw one card, auto-stand.
fn double_down(state: &mut GameState) -> Result<GameState, GameError> {
    let bet = state.player.hands[state.player.active_hand].bet;
    state.player.chips -= bet;

    let hand = state
        .player
        .active_hand_mut()
        .expect("validated by is_valid_action");
    hand.bet *= 2;
    hand.doubled = true;

    let card = state.deck.draw().ok_or(GameError::DeckEmpty)?;
    let hand = state
        .player
        .active_hand_mut()
        .expect("hand still exists");
    hand.hand.push(card);

    if hand.hand.is_bust() {
        state.message = Some("Double down — bust!".to_string());
    } else {
        state.message = Some("Double down!".to_string());
    }

    advance_hand(state);
    Ok(state.clone())
}

/// Player splits a pair — create two hands from the pair.
fn split(state: &mut GameState, rng: &mut impl rand::Rng) -> Result<GameState, GameError> {
    let active = state.player.active_hand;
    let hand = &state.player.hands[active];

    if !hand.hand.can_split() {
        return Err(GameError::CannotSplit);
    }

    let bet = hand.bet;
    let cards = hand.hand.cards().to_vec();

    // Deduct bet for the new hand
    state.player.chips -= bet;

    // Create two new hands from the split
    let mut hand1 = HandState::new(bet);
    hand1.hand.push(cards[0]);

    let mut hand2 = HandState::new(bet);
    hand2.hand.push(cards[1]);

    // Deal one card to each hand
    let c1 = state.deck.draw().ok_or(GameError::DeckEmpty)?;
    let c2 = state.deck.draw().ok_or(GameError::DeckEmpty)?;
    hand1.hand.push(c1);
    hand2.hand.push(c2);

    // Replace the current hand and insert the second
    state.player.hands[active] = hand1;
    state.player.hands.insert(active + 1, hand2);

    // If split aces, one card each and auto-stand both
    if cards[0].rank == crate::game::card::Rank::Ace {
        state.player.hands[active].stood = true;
        state.player.hands[active + 1].stood = true;
        state.message = Some("Split aces — one card each.".to_string());
        advance_hand(state);
    } else {
        let _ = rng; // rng passed for interface consistency
        state.message = Some("Split! Play your first hand.".to_string());
    }

    Ok(state.clone())
}

/// Start a new round with fresh deck if needed.
fn new_round(
    mut state: GameState,
    rng: &mut impl rand::Rng,
) -> Result<GameState, GameError> {
    // Re-shuffle if deck is low
    if state.deck.remaining() < 15 {
        state.deck = Deck::new_shuffled(rng);
    }

    state.phase = GamePhase::Betting;
    state.player.hands.clear();
    state.player.active_hand = 0;
    state.dealer_hand = Hand::new();
    state.results.clear();
    state.message = Some("Place your bet!".to_string());

    Ok(state)
}

/// Advance to the next unresolved hand, or to the dealer turn.
fn advance_hand(state: &mut GameState) {
    // Find next unresolved hand after current
    let next = (state.player.active_hand + 1..state.player.hands.len())
        .find(|&i| {
            let h = &state.player.hands[i];
            !h.stood && !h.hand.is_bust() && !h.doubled
        });

    if let Some(next_idx) = next {
        state.player.active_hand = next_idx;
        state.message = Some(format!("Playing hand {}.", next_idx + 1));
    } else if state.player.all_hands_resolved() {
        // All hands done — check if all busted
        let all_bust = state.player.hands.iter().all(|h| h.hand.is_bust());
        if all_bust {
            // Skip dealer turn, go straight to resolution
            *state = resolve_round(state.clone());
        } else {
            *state = play_dealer(state.clone());
        }
    }
}

/// Run the dealer's turn — draw cards until 17 or higher.
pub fn play_dealer(mut state: GameState) -> GameState {
    state.phase = GamePhase::DealerTurn;

    loop {
        let value = state.dealer_hand.value();
        match value {
            crate::game::hand::HandValue::Value(v) if v < DEALER_STAND_VALUE => {
                if let Some(card) = state.deck.draw() {
                    state.dealer_hand.push(card);
                } else {
                    break;
                }
            }
            _ => break,
        }
    }

    resolve_round(state)
}

/// Resolve the round — compare hands and calculate payouts.
pub fn resolve_round(mut state: GameState) -> GameState {
    state.phase = GamePhase::Resolution;

    let dealer_value = state.dealer_hand.value();
    let dealer_bj = state.dealer_hand.is_blackjack();

    let mut results = Vec::new();

    for hand_state in &state.player.hands {
        let player_value = hand_state.hand.value();
        let player_bj = hand_state.hand.is_blackjack();

        let result = rules::determine_result(player_value, dealer_value, player_bj, dealer_bj);
        results.push(result);
    }

    // Apply payouts: return bets for wins/pushes, add winnings
    for (i, result) in results.iter().enumerate() {
        let bet = state.player.hands[i].bet;
        match result {
            RoundResult::Win => {
                state.player.chips += bet * 2; // original bet + 1:1 winnings
            }
            RoundResult::Blackjack => {
                let winnings = bet * rules::BLACKJACK_PAYOUT_NUM / rules::BLACKJACK_PAYOUT_DEN;
                state.player.chips += bet + winnings; // original bet + 3:2 winnings
            }
            RoundResult::Push => {
                state.player.chips += bet; // return original bet
            }
            RoundResult::Lose | RoundResult::Bust => {
                // Bet already deducted when placed
            }
        }
    }

    let result_msg = format_results(&results);
    state.results = results;
    state.message = Some(format!("{} Press Enter for next round.", result_msg));

    state
}

/// Format round results into a human-readable message.
fn format_results(results: &[RoundResult]) -> String {
    if results.len() == 1 {
        match results[0] {
            RoundResult::Win => "You win!".to_string(),
            RoundResult::Blackjack => "Blackjack! You win!".to_string(),
            RoundResult::Lose => "Dealer wins.".to_string(),
            RoundResult::Push => "Push — it's a tie.".to_string(),
            RoundResult::Bust => "Bust — you lose.".to_string(),
        }
    } else {
        results
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let label = match r {
                    RoundResult::Win => "Win",
                    RoundResult::Blackjack => "Blackjack",
                    RoundResult::Lose => "Lose",
                    RoundResult::Push => "Push",
                    RoundResult::Bust => "Bust",
                };
                format!("Hand {}: {}", i + 1, label)
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::card::{Card, Deck, Rank, Suit};
    use crate::game::hand::HandValue;
    use crate::game::player::PlayerState;
    use rand::SeedableRng;

    fn c(rank: Rank) -> Card {
        Card::new(Suit::Spades, rank)
    }

    /// Build a betting-phase game state with a deterministic deck.
    /// `draw_order` lists cards in the order they will be drawn.
    /// Pads with filler cards to avoid the < 15 reshuffle threshold.
    fn betting_state(chips: u32, draw_order: &[Card]) -> GameState {
        let filler = Card::new(Suit::Hearts, Rank::Two);
        let mut cards = vec![filler; 15]; // padding at bottom of deck
        let mut draw_cards: Vec<Card> = draw_order.to_vec();
        draw_cards.reverse(); // pop() draws from end
        cards.extend(draw_cards);
        GameState {
            phase: GamePhase::Betting,
            player: PlayerState::new(chips),
            dealer_hand: Hand::new(),
            deck: Deck::from_cards(cards),
            results: Vec::new(),
            message: None,
        }
    }

    fn test_rng() -> rand::rngs::SmallRng {
        rand::rngs::SmallRng::seed_from_u64(0)
    }

    // -- PlaceBet --

    #[test]
    fn test_place_bet_deals_four_cards() {
        // Deal order: p1, d1, p2, d2
        let deck = [c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven)];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let result = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();

        assert_eq!(result.player.hands[0].hand.len(), 2);
        assert_eq!(result.dealer_hand.len(), 2);
        // Player got 5 and 6, dealer got K and 7
        assert_eq!(result.player.hands[0].hand.cards()[0].rank, Rank::Five);
        assert_eq!(result.player.hands[0].hand.cards()[1].rank, Rank::Six);
        assert_eq!(result.dealer_hand.cards()[0].rank, Rank::King);
        assert_eq!(result.dealer_hand.cards()[1].rank, Rank::Seven);
    }

    #[test]
    fn test_place_bet_deducts_chips() {
        let deck = [c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven)];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let result = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
        assert_eq!(result.player.chips, 900);
    }

    #[test]
    fn test_place_bet_zero_rejected() {
        let deck = [c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven)];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let err = process_action(state, PlayerAction::PlaceBet(0), &mut rng).unwrap_err();
        assert!(matches!(err, GameError::InvalidBet(0)));
    }

    #[test]
    fn test_place_bet_exceeds_chips_rejected() {
        let deck = [c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven)];
        let state = betting_state(50, &deck);
        let mut rng = test_rng();

        let err = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap_err();
        assert!(matches!(
            err,
            GameError::InsufficientChips { have: 50, need: 100 }
        ));
    }

    #[test]
    fn test_place_bet_natural_blackjack_auto_resolves() {
        // Player: A + K = blackjack, Dealer: 7 + 9 = 16
        let deck = [c(Rank::Ace), c(Rank::Seven), c(Rank::King), c(Rank::Nine)];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let result = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
        assert_eq!(result.phase, GamePhase::Resolution);
        assert_eq!(result.results, vec![RoundResult::Blackjack]);
        // 1000 - 100 (bet) + 100 (bet back) + 150 (3:2 winnings) = 1150
        assert_eq!(result.player.chips, 1150);
    }

    // -- Hit --

    #[test]
    fn test_hit_adds_card_to_hand() {
        // Player: 5+6=11, next card: 3 → 14
        let deck = [
            c(Rank::Five),
            c(Rank::King),
            c(Rank::Six),
            c(Rank::Seven),
            c(Rank::Three),
        ];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
        assert_eq!(state.phase, GamePhase::PlayerTurn);

        let state = process_action(state, PlayerAction::Hit, &mut rng).unwrap();
        assert_eq!(state.player.hands[0].hand.len(), 3);
        assert_eq!(
            state.player.hands[0].hand.value(),
            HandValue::Value(14)
        );
    }

    #[test]
    fn test_hit_bust_triggers_resolution() {
        // Player: K+Q=20, next card: 5 → bust (25)
        // Dealer: 7+9=16
        let deck = [
            c(Rank::King),
            c(Rank::Seven),
            c(Rank::Queen),
            c(Rank::Nine),
            c(Rank::Five),
        ];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
        let state = process_action(state, PlayerAction::Hit, &mut rng).unwrap();

        // Player busted with single hand → all hands resolved → skip dealer, resolve
        assert_eq!(state.phase, GamePhase::Resolution);
        assert_eq!(state.results, vec![RoundResult::Bust]);
    }

    #[test]
    fn test_hit_21_auto_stands() {
        // Player: 5+6=11, next card: K → 21 auto-stand
        // Dealer: 9+8=17 stands
        let deck = [
            c(Rank::Five),
            c(Rank::Nine),
            c(Rank::Six),
            c(Rank::Eight),
            c(Rank::King),
        ];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
        let state = process_action(state, PlayerAction::Hit, &mut rng).unwrap();

        // Auto-stand on 21 → dealer plays (17 stands) → resolve → player wins (21 > 17)
        assert_eq!(state.phase, GamePhase::Resolution);
        assert_eq!(state.results, vec![RoundResult::Win]);
    }

    // -- Stand --

    #[test]
    fn test_stand_marks_hand_stood() {
        // Player: K+9=19, Dealer: 7+8=15, dealer draws 5→20
        let deck = [
            c(Rank::King),
            c(Rank::Seven),
            c(Rank::Nine),
            c(Rank::Eight),
            c(Rank::Five), // dealer draws this → 15+5=20
        ];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
        let state = process_action(state, PlayerAction::Stand, &mut rng).unwrap();

        // Dealer 20 > Player 19 → Lose
        assert_eq!(state.phase, GamePhase::Resolution);
        assert_eq!(state.results, vec![RoundResult::Lose]);
    }

    #[test]
    fn test_stand_triggers_dealer_turn() {
        // Player: K+9=19, Dealer: K+8=18
        let deck = [
            c(Rank::King),
            c(Rank::King),
            c(Rank::Nine),
            c(Rank::Eight),
        ];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
        let state = process_action(state, PlayerAction::Stand, &mut rng).unwrap();

        // Dealer stands on 18, player wins with 19
        assert_eq!(state.phase, GamePhase::Resolution);
        assert_eq!(state.results, vec![RoundResult::Win]);
    }

    // -- DoubleDown --

    #[test]
    fn test_double_down_doubles_bet() {
        // Player: 5+6=11, double down draws 9 → 20
        // Dealer: 7+8=15, draws 5→20 → push
        let deck = [
            c(Rank::Five),
            c(Rank::Seven),
            c(Rank::Six),
            c(Rank::Eight),
            c(Rank::Nine), // double down card → 5+6+9=20
            c(Rank::Five), // dealer draws → 15+5=20
        ];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
        assert_eq!(state.player.chips, 900);

        let state = process_action(state, PlayerAction::DoubleDown, &mut rng).unwrap();
        assert_eq!(state.phase, GamePhase::Resolution);
        // Bet doubled to 200, chips: 900 - 100 (extra) = 800
        // Push: get 200 back → 800 + 200 = 1000
        assert_eq!(state.results, vec![RoundResult::Push]);
        assert_eq!(state.player.chips, 1000);
    }

    #[test]
    fn test_double_down_draws_one_card() {
        // Player: 5+6=11, double draws K → 21
        // Dealer: 9+8=17
        let deck = [
            c(Rank::Five),
            c(Rank::Nine),
            c(Rank::Six),
            c(Rank::Eight),
            c(Rank::King),
        ];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
        let state = process_action(state, PlayerAction::DoubleDown, &mut rng).unwrap();

        // Hand should have exactly 3 cards
        assert_eq!(state.player.hands[0].hand.len(), 3);
        assert_eq!(state.phase, GamePhase::Resolution);
        assert_eq!(state.results, vec![RoundResult::Win]);
    }

    // -- Split --

    #[test]
    fn test_split_creates_two_hands() {
        // Player: 8+8=pair, split draws 5, 6
        // Deck: p1=8, d1=K, p2=8, d2=7, split_c1=5, split_c2=6
        let deck = [
            c(Rank::Eight),
            c(Rank::King),
            c(Rank::Eight),
            c(Rank::Seven),
            c(Rank::Five), // hand1 gets this: 8+5=13
            c(Rank::Six),  // hand2 gets this: 8+6=14
        ];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
        let state = process_action(state, PlayerAction::Split, &mut rng).unwrap();

        assert_eq!(state.player.hands.len(), 2);
        assert_eq!(state.player.hands[0].hand.len(), 2);
        assert_eq!(state.player.hands[1].hand.len(), 2);
        assert_eq!(state.player.hands[0].bet, 100);
        assert_eq!(state.player.hands[1].bet, 100);
    }

    #[test]
    fn test_split_deducts_bet_for_new_hand() {
        let deck = [
            c(Rank::Eight),
            c(Rank::King),
            c(Rank::Eight),
            c(Rank::Seven),
            c(Rank::Five),
            c(Rank::Six),
        ];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
        assert_eq!(state.player.chips, 900); // bet deducted

        let state = process_action(state, PlayerAction::Split, &mut rng).unwrap();
        assert_eq!(state.player.chips, 800); // split bet deducted
    }

    #[test]
    fn test_split_aces_auto_stand_both() {
        // Player: A+A, split draws 5, 6
        // Dealer: K+7=17
        let deck = [
            c(Rank::Ace),
            c(Rank::King),
            c(Rank::Ace),
            c(Rank::Seven),
            c(Rank::Five), // hand1: A+5=16
            c(Rank::Six),  // hand2: A+6=17
        ];
        let state = betting_state(1000, &deck);
        let mut rng = test_rng();

        let state = process_action(state, PlayerAction::PlaceBet(100), &mut rng).unwrap();
        let state = process_action(state, PlayerAction::Split, &mut rng).unwrap();

        // Split aces → both hands auto-stood → dealer plays → resolve
        assert_eq!(state.phase, GamePhase::Resolution);
        assert!(state.player.hands[0].stood);
        assert!(state.player.hands[1].stood);
    }

    // -- play_dealer --

    #[test]
    fn test_dealer_hits_below_17() {
        // Dealer has 12, should draw
        let mut dealer = Hand::new();
        dealer.push(c(Rank::Five));
        dealer.push(c(Rank::Seven));

        let mut player_hand = HandState::new(100);
        player_hand.hand.push(c(Rank::King));
        player_hand.hand.push(c(Rank::Nine));
        player_hand.stood = true;

        // Dealer draws 6 → 18
        let deck = Deck::from_cards(vec![c(Rank::Six)]);

        let state = GameState {
            phase: GamePhase::PlayerTurn,
            player: PlayerState {
                chips: 900,
                hands: vec![player_hand],
                active_hand: 0,
            },
            dealer_hand: dealer,
            deck,
            results: Vec::new(),
            message: None,
        };

        let result = play_dealer(state);
        assert_eq!(result.phase, GamePhase::Resolution);
        assert_eq!(result.dealer_hand.len(), 3); // drew one card
        assert_eq!(result.dealer_hand.value(), HandValue::Value(18));
    }

    #[test]
    fn test_dealer_stands_on_17() {
        let mut dealer = Hand::new();
        dealer.push(c(Rank::King));
        dealer.push(c(Rank::Seven)); // 17

        let mut player_hand = HandState::new(100);
        player_hand.hand.push(c(Rank::King));
        player_hand.hand.push(c(Rank::Nine));
        player_hand.stood = true;

        let state = GameState {
            phase: GamePhase::PlayerTurn,
            player: PlayerState {
                chips: 900,
                hands: vec![player_hand],
                active_hand: 0,
            },
            dealer_hand: dealer,
            deck: Deck::from_cards(vec![]),
            results: Vec::new(),
            message: None,
        };

        let result = play_dealer(state);
        assert_eq!(result.dealer_hand.len(), 2); // no cards drawn
        assert_eq!(result.dealer_hand.value(), HandValue::Value(17));
    }

    #[test]
    fn test_dealer_busts() {
        let mut dealer = Hand::new();
        dealer.push(c(Rank::King));
        dealer.push(c(Rank::Six)); // 16

        let mut player_hand = HandState::new(100);
        player_hand.hand.push(c(Rank::King));
        player_hand.hand.push(c(Rank::Nine));
        player_hand.stood = true;

        // Dealer draws K → 26 bust
        let deck = Deck::from_cards(vec![c(Rank::King)]);

        let state = GameState {
            phase: GamePhase::PlayerTurn,
            player: PlayerState {
                chips: 900,
                hands: vec![player_hand],
                active_hand: 0,
            },
            dealer_hand: dealer,
            deck,
            results: Vec::new(),
            message: None,
        };

        let result = play_dealer(state);
        assert_eq!(result.dealer_hand.value(), HandValue::Bust);
        assert_eq!(result.results, vec![RoundResult::Win]);
    }

    // -- resolve_round payouts --

    #[test]
    fn test_resolve_win_pays_2x_bet() {
        // Player 20, Dealer 18 → Win
        let mut player_hand = HandState::new(100);
        player_hand.hand.push(c(Rank::King));
        player_hand.hand.push(c(Rank::Queen));
        player_hand.stood = true;

        let mut dealer = Hand::new();
        dealer.push(c(Rank::King));
        dealer.push(c(Rank::Eight));

        let state = GameState {
            phase: GamePhase::DealerTurn,
            player: PlayerState {
                chips: 900,
                hands: vec![player_hand],
                active_hand: 0,
            },
            dealer_hand: dealer,
            deck: Deck::from_cards(vec![]),
            results: Vec::new(),
            message: None,
        };

        let result = resolve_round(state);
        // 900 + 200 (bet + winnings) = 1100
        assert_eq!(result.player.chips, 1100);
    }

    #[test]
    fn test_resolve_blackjack_pays_3_to_2() {
        // Player A+K = blackjack, Dealer 18
        let mut player_hand = HandState::new(100);
        player_hand.hand.push(c(Rank::Ace));
        player_hand.hand.push(c(Rank::King));

        let mut dealer = Hand::new();
        dealer.push(c(Rank::King));
        dealer.push(c(Rank::Eight));

        let state = GameState {
            phase: GamePhase::DealerTurn,
            player: PlayerState {
                chips: 900,
                hands: vec![player_hand],
                active_hand: 0,
            },
            dealer_hand: dealer,
            deck: Deck::from_cards(vec![]),
            results: Vec::new(),
            message: None,
        };

        let result = resolve_round(state);
        // 900 + 100 (bet back) + 150 (3:2 winnings) = 1150
        assert_eq!(result.player.chips, 1150);
    }

    #[test]
    fn test_resolve_push_returns_bet() {
        // Player 20, Dealer 20 → Push
        let mut player_hand = HandState::new(100);
        player_hand.hand.push(c(Rank::King));
        player_hand.hand.push(c(Rank::Queen));
        player_hand.stood = true;

        let mut dealer = Hand::new();
        dealer.push(c(Rank::King));
        dealer.push(c(Rank::Queen));

        let state = GameState {
            phase: GamePhase::DealerTurn,
            player: PlayerState {
                chips: 900,
                hands: vec![player_hand],
                active_hand: 0,
            },
            dealer_hand: dealer,
            deck: Deck::from_cards(vec![]),
            results: Vec::new(),
            message: None,
        };

        let result = resolve_round(state);
        // 900 + 100 (bet returned) = 1000
        assert_eq!(result.player.chips, 1000);
    }

    #[test]
    fn test_resolve_loss_keeps_nothing() {
        // Player 17, Dealer 20 → Lose
        let mut player_hand = HandState::new(100);
        player_hand.hand.push(c(Rank::King));
        player_hand.hand.push(c(Rank::Seven));
        player_hand.stood = true;

        let mut dealer = Hand::new();
        dealer.push(c(Rank::King));
        dealer.push(c(Rank::Queen));

        let state = GameState {
            phase: GamePhase::DealerTurn,
            player: PlayerState {
                chips: 900,
                hands: vec![player_hand],
                active_hand: 0,
            },
            dealer_hand: dealer,
            deck: Deck::from_cards(vec![]),
            results: Vec::new(),
            message: None,
        };

        let result = resolve_round(state);
        // 900, nothing returned
        assert_eq!(result.player.chips, 900);
    }

    #[test]
    fn test_resolve_multiple_hands() {
        // Hand1: 20 vs dealer 18 → Win, Hand2: 17 vs dealer 18 → Lose
        let mut hand1 = HandState::new(100);
        hand1.hand.push(c(Rank::King));
        hand1.hand.push(c(Rank::Queen));
        hand1.stood = true;

        let mut hand2 = HandState::new(100);
        hand2.hand.push(c(Rank::King));
        hand2.hand.push(c(Rank::Seven));
        hand2.stood = true;

        let mut dealer = Hand::new();
        dealer.push(c(Rank::King));
        dealer.push(c(Rank::Eight));

        let state = GameState {
            phase: GamePhase::DealerTurn,
            player: PlayerState {
                chips: 800, // 1000 - 100 - 100
                hands: vec![hand1, hand2],
                active_hand: 0,
            },
            dealer_hand: dealer,
            deck: Deck::from_cards(vec![]),
            results: Vec::new(),
            message: None,
        };

        let result = resolve_round(state);
        assert_eq!(result.results, vec![RoundResult::Win, RoundResult::Lose]);
        // 800 + 200 (hand1 win) + 0 (hand2 lose) = 1000
        assert_eq!(result.player.chips, 1000);
    }

    // -- NewRound --

    #[test]
    fn test_new_round_resets_state() {
        let state = GameState {
            phase: GamePhase::Resolution,
            player: PlayerState {
                chips: 1100,
                hands: vec![HandState::new(100)],
                active_hand: 0,
            },
            dealer_hand: Hand::new(),
            deck: Deck::from_cards(vec![c(Rank::Five); 20]),
            results: vec![RoundResult::Win],
            message: Some("done".to_string()),
        };
        let mut rng = test_rng();

        let result = process_action(state, PlayerAction::NewRound, &mut rng).unwrap();
        assert_eq!(result.phase, GamePhase::Betting);
        assert!(result.player.hands.is_empty());
        assert!(result.results.is_empty());
        assert_eq!(result.player.chips, 1100);
    }

    // -- Invalid action --

    #[test]
    fn test_invalid_action_returns_error() {
        let state = GameState {
            phase: GamePhase::Betting,
            player: PlayerState::new(1000),
            dealer_hand: Hand::new(),
            deck: Deck::from_cards(vec![]),
            results: Vec::new(),
            message: None,
        };
        let mut rng = test_rng();

        let err = process_action(state, PlayerAction::Hit, &mut rng).unwrap_err();
        assert!(matches!(err, GameError::InvalidAction { .. }));
    }
}
