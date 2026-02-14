use crate::game::actions::PlayerAction;
use crate::game::hand::HandValue;
use crate::game::state::{GamePhase, GameState, RoundResult};

/// Blackjack pays 3:2 (numerator).
pub const BLACKJACK_PAYOUT_NUM: u32 = 3;
/// Blackjack pays 3:2 (denominator).
pub const BLACKJACK_PAYOUT_DEN: u32 = 2;
/// Dealer must stand on this value or higher.
pub const DEALER_STAND_VALUE: u8 = 17;

/// Check if an action is valid given the current game state.
pub fn is_valid_action(state: &GameState, action: &PlayerAction) -> bool {
    match (&state.phase, action) {
        (GamePhase::Betting, PlayerAction::PlaceBet(_)) => true,
        (GamePhase::PlayerTurn, PlayerAction::Hit) => {
            state.player.active_hand().is_some_and(|h| !h.stood && !h.hand.is_bust())
        }
        (GamePhase::PlayerTurn, PlayerAction::Stand) => {
            state.player.active_hand().is_some_and(|h| !h.stood && !h.hand.is_bust())
        }
        (GamePhase::PlayerTurn, PlayerAction::DoubleDown) => {
            state.player.active_hand().is_some_and(|h| {
                h.hand.len() == 2
                    && !h.stood
                    && !h.hand.is_bust()
                    && state.player.chips >= h.bet
            })
        }
        (GamePhase::PlayerTurn, PlayerAction::Split) => {
            state.player.active_hand().is_some_and(|h| {
                h.hand.can_split() && state.player.chips >= h.bet
            })
        }
        (GamePhase::Resolution, PlayerAction::NewRound) => true,
        _ => false,
    }
}

/// Calculate the payout for a round result.
///
/// Returns a signed value: positive for winnings (on top of bet return),
/// negative for losses, zero for push.
pub fn calculate_payout(bet: u32, result: RoundResult) -> i32 {
    match result {
        RoundResult::Win => bet as i32,
        RoundResult::Blackjack => {
            (bet * BLACKJACK_PAYOUT_NUM / BLACKJACK_PAYOUT_DEN) as i32
        }
        RoundResult::Lose | RoundResult::Bust => -(bet as i32),
        RoundResult::Push => 0,
    }
}

/// Determine the result of a single player hand vs the dealer hand.
pub fn determine_result(player_value: HandValue, dealer_value: HandValue, player_blackjack: bool, dealer_blackjack: bool) -> RoundResult {
    if player_value == HandValue::Bust {
        return RoundResult::Bust;
    }

    if player_blackjack && !dealer_blackjack {
        return RoundResult::Blackjack;
    }

    if dealer_blackjack && !player_blackjack {
        return RoundResult::Lose;
    }

    if player_blackjack && dealer_blackjack {
        return RoundResult::Push;
    }

    let player_val = player_value.as_u8().expect("checked not bust above");

    match dealer_value {
        HandValue::Bust => RoundResult::Win,
        HandValue::Value(dealer_val) => {
            if player_val > dealer_val {
                RoundResult::Win
            } else if player_val < dealer_val {
                RoundResult::Lose
            } else {
                RoundResult::Push
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::card::{Card, Deck, Rank, Suit};
    use crate::game::hand::Hand;
    use crate::game::player::{HandState, PlayerState};

    fn card(rank: Rank) -> Card {
        Card::new(Suit::Spades, rank)
    }

    /// Build a GameState in PlayerTurn phase with the given chips, bet, and hand cards.
    fn player_turn_state(chips: u32, bet: u32, ranks: &[Rank]) -> GameState {
        let mut hand = Hand::new();
        for &r in ranks {
            hand.push(card(r));
        }
        let hand_state = HandState {
            hand,
            bet,
            stood: false,
            doubled: false,
        };
        GameState {
            phase: GamePhase::PlayerTurn,
            player: PlayerState {
                chips,
                hands: vec![hand_state],
                active_hand: 0,
            },
            dealer_hand: Hand::new(),
            deck: Deck::from_cards(vec![]),
            results: Vec::new(),
            message: None,
        }
    }

    // -- is_valid_action --

    #[test]
    fn test_valid_bet_during_betting() {
        let state = GameState {
            phase: GamePhase::Betting,
            player: PlayerState::new(1000),
            dealer_hand: Hand::new(),
            deck: Deck::from_cards(vec![]),
            results: Vec::new(),
            message: None,
        };
        assert!(is_valid_action(&state, &PlayerAction::PlaceBet(100)));
    }

    #[test]
    fn test_invalid_hit_during_betting() {
        let state = GameState {
            phase: GamePhase::Betting,
            player: PlayerState::new(1000),
            dealer_hand: Hand::new(),
            deck: Deck::from_cards(vec![]),
            results: Vec::new(),
            message: None,
        };
        assert!(!is_valid_action(&state, &PlayerAction::Hit));
    }

    #[test]
    fn test_valid_hit_during_player_turn() {
        let state = player_turn_state(1000, 100, &[Rank::Five, Rank::Six]);
        assert!(is_valid_action(&state, &PlayerAction::Hit));
    }

    #[test]
    fn test_valid_stand_during_player_turn() {
        let state = player_turn_state(1000, 100, &[Rank::Five, Rank::Six]);
        assert!(is_valid_action(&state, &PlayerAction::Stand));
    }

    #[test]
    fn test_valid_double_down_two_cards_enough_chips() {
        let state = player_turn_state(1000, 100, &[Rank::Five, Rank::Six]);
        assert!(is_valid_action(&state, &PlayerAction::DoubleDown));
    }

    #[test]
    fn test_invalid_double_down_three_cards() {
        let state = player_turn_state(1000, 100, &[Rank::Five, Rank::Six, Rank::Two]);
        assert!(!is_valid_action(&state, &PlayerAction::DoubleDown));
    }

    #[test]
    fn test_invalid_double_down_insufficient_chips() {
        let state = player_turn_state(50, 100, &[Rank::Five, Rank::Six]);
        assert!(!is_valid_action(&state, &PlayerAction::DoubleDown));
    }

    #[test]
    fn test_valid_split_pair_enough_chips() {
        let state = player_turn_state(1000, 100, &[Rank::Eight, Rank::Eight]);
        assert!(is_valid_action(&state, &PlayerAction::Split));
    }

    #[test]
    fn test_invalid_split_not_pair() {
        let state = player_turn_state(1000, 100, &[Rank::Eight, Rank::Nine]);
        assert!(!is_valid_action(&state, &PlayerAction::Split));
    }

    #[test]
    fn test_invalid_split_insufficient_chips() {
        let state = player_turn_state(50, 100, &[Rank::Eight, Rank::Eight]);
        assert!(!is_valid_action(&state, &PlayerAction::Split));
    }

    #[test]
    fn test_valid_new_round_during_resolution() {
        let state = GameState {
            phase: GamePhase::Resolution,
            player: PlayerState::new(1000),
            dealer_hand: Hand::new(),
            deck: Deck::from_cards(vec![]),
            results: Vec::new(),
            message: None,
        };
        assert!(is_valid_action(&state, &PlayerAction::NewRound));
    }

    #[test]
    fn test_invalid_action_wrong_phase() {
        let state = GameState {
            phase: GamePhase::Resolution,
            player: PlayerState::new(1000),
            dealer_hand: Hand::new(),
            deck: Deck::from_cards(vec![]),
            results: Vec::new(),
            message: None,
        };
        assert!(!is_valid_action(&state, &PlayerAction::Hit));
    }

    // -- calculate_payout --

    #[test]
    fn test_payout_win() {
        assert_eq!(calculate_payout(100, RoundResult::Win), 100);
    }

    #[test]
    fn test_payout_blackjack() {
        // 100 * 3 / 2 = 150
        assert_eq!(calculate_payout(100, RoundResult::Blackjack), 150);
    }

    #[test]
    fn test_payout_lose() {
        assert_eq!(calculate_payout(100, RoundResult::Lose), -100);
    }

    #[test]
    fn test_payout_bust() {
        assert_eq!(calculate_payout(100, RoundResult::Bust), -100);
    }

    #[test]
    fn test_payout_push() {
        assert_eq!(calculate_payout(100, RoundResult::Push), 0);
    }

    // -- determine_result --

    #[test]
    fn test_result_player_busts() {
        assert_eq!(
            determine_result(HandValue::Bust, HandValue::Value(17), false, false),
            RoundResult::Bust
        );
    }

    #[test]
    fn test_result_player_blackjack_dealer_no() {
        assert_eq!(
            determine_result(HandValue::Value(21), HandValue::Value(20), true, false),
            RoundResult::Blackjack
        );
    }

    #[test]
    fn test_result_dealer_blackjack_player_no() {
        assert_eq!(
            determine_result(HandValue::Value(20), HandValue::Value(21), false, true),
            RoundResult::Lose
        );
    }

    #[test]
    fn test_result_both_blackjack() {
        assert_eq!(
            determine_result(HandValue::Value(21), HandValue::Value(21), true, true),
            RoundResult::Push
        );
    }

    #[test]
    fn test_result_dealer_busts_player_stands() {
        assert_eq!(
            determine_result(HandValue::Value(18), HandValue::Bust, false, false),
            RoundResult::Win
        );
    }

    #[test]
    fn test_result_player_higher() {
        assert_eq!(
            determine_result(HandValue::Value(20), HandValue::Value(18), false, false),
            RoundResult::Win
        );
    }

    #[test]
    fn test_result_dealer_higher() {
        assert_eq!(
            determine_result(HandValue::Value(16), HandValue::Value(18), false, false),
            RoundResult::Lose
        );
    }

    #[test]
    fn test_result_equal_values() {
        assert_eq!(
            determine_result(HandValue::Value(18), HandValue::Value(18), false, false),
            RoundResult::Push
        );
    }
}
