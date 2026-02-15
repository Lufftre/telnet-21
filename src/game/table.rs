use crate::game::card::Deck;
use crate::game::error::GameError;
use crate::game::hand::{Hand, HandValue};
use crate::game::player::HandState;
use crate::game::rules::{self, DEALER_STAND_VALUE};
use crate::game::state::RoundResult;

pub const MAX_SEATS: usize = 5;
pub type SeatId = usize;

/// Phase of a multiplayer round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TablePhase {
    /// No round active — need at least 1 player to start.
    WaitingForPlayers,
    /// All seated players must place bets before dealing.
    Betting,
    /// Cards being dealt (transient).
    Dealing,
    /// A specific player's turn to act.
    PlayerTurn { active_seat: SeatId },
    /// Dealer reveals hole card and draws to 17+.
    DealerTurn,
    /// Round complete, showing results. Wait for players to ready up.
    Resolution,
}

/// A player seated at the table.
#[derive(Debug, Clone)]
pub struct SeatState {
    /// Display name (e.g., "Player 1" or chosen name).
    pub name: String,
    /// Chip count.
    pub chips: u32,
    /// Hands in this round (empty = not dealt in yet).
    pub hands: Vec<HandState>,
    /// Index of hand currently being played (for splits).
    pub active_hand: usize,
    /// Per-hand results after resolution.
    pub results: Vec<RoundResult>,
    /// True if this player was dealt into the current round.
    pub in_round: bool,
    /// True if this player has placed their bet this round.
    pub has_bet: bool,
    /// True if this player has acknowledged resolution (ready for next round).
    pub ready: bool,
}

impl SeatState {
    /// True if all hands are either stood, busted, or doubled.
    pub fn all_hands_resolved(&self) -> bool {
        self.hands
            .iter()
            .all(|h| h.stood || h.hand.is_bust() || h.doubled)
    }

    /// Get a reference to the currently active hand, if any.
    pub fn active_hand(&self) -> Option<&HandState> {
        self.hands.get(self.active_hand)
    }

    /// Get a mutable reference to the currently active hand, if any.
    pub fn active_hand_mut(&mut self) -> Option<&mut HandState> {
        self.hands.get_mut(self.active_hand)
    }
}

/// Actions scoped to a specific seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableAction {
    PlaceBet(u32),
    Hit,
    Stand,
    DoubleDown,
    Split,
    ReadyForNextRound,
}

/// The complete state of the multiplayer table.
#[derive(Debug, Clone)]
pub struct TableState {
    pub phase: TablePhase,
    /// Seats 0-4. None = empty seat.
    pub seats: [Option<SeatState>; MAX_SEATS],
    pub dealer_hand: Hand,
    pub deck: Deck,
    pub message: Option<String>,
    /// Set when cards are dealt; cleared when animation completes.
    pub deal_started: Option<std::time::Instant>,
}

impl TableState {
    /// Create a new empty table.
    pub fn new() -> Self {
        Self {
            phase: TablePhase::WaitingForPlayers,
            seats: Default::default(),
            dealer_hand: Hand::new(),
            deck: Deck::from_cards(vec![]),
            message: None,
            deal_started: None,
        }
    }

    /// Count of occupied seats.
    pub fn player_count(&self) -> usize {
        self.seats.iter().filter(|s| s.is_some()).count()
    }

    /// Count of players dealt into the current round.
    pub fn in_round_count(&self) -> usize {
        self.seats
            .iter()
            .filter(|s| s.as_ref().is_some_and(|p| p.in_round))
            .count()
    }

    /// Find the first empty seat. Returns None if table is full.
    pub fn find_empty_seat(&self) -> Option<SeatId> {
        self.seats.iter().position(|s| s.is_none())
    }

    /// Get an iterator of (seat_id, &SeatState) for occupied seats.
    pub fn occupied_seats(&self) -> impl Iterator<Item = (SeatId, &SeatState)> {
        self.seats
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.as_ref().map(|p| (i, p)))
    }

    /// Get an iterator of (seat_id, &SeatState) for in-round players.
    pub fn in_round_seats(&self) -> impl Iterator<Item = (SeatId, &SeatState)> {
        self.occupied_seats().filter(|(_, p)| p.in_round)
    }

    /// Check if all in-round players have placed bets.
    pub fn all_bets_placed(&self) -> bool {
        self.in_round_count() > 0
            && self
                .seats
                .iter()
                .filter_map(|s| s.as_ref())
                .filter(|p| p.in_round)
                .all(|p| p.has_bet)
    }

    /// Check if all in-round players are ready for next round.
    pub fn all_ready(&self) -> bool {
        self.in_round_count() > 0
            && self
                .seats
                .iter()
                .filter_map(|s| s.as_ref())
                .filter(|p| p.in_round)
                .all(|p| p.ready)
    }

    /// Find the next seat (after `after`) with an unresolved hand.
    /// Returns None if all players are done.
    pub fn next_active_seat(&self, after: SeatId) -> Option<SeatId> {
        // Search seats after `after`, then wrap around
        let order = (after + 1..MAX_SEATS).chain(0..=after);
        for seat_id in order {
            if let Some(player) = &self.seats[seat_id]
                && player.in_round && !player.all_hands_resolved()
            {
                return Some(seat_id);
            }
        }
        None
    }
}

impl Default for TableState {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Join / Leave
// ---------------------------------------------------------------------------

/// Add a player to the table. Returns their seat ID.
pub fn join_table(
    table: &mut TableState,
    name: String,
    starting_chips: u32,
) -> Result<SeatId, GameError> {
    let seat_id = table
        .find_empty_seat()
        .ok_or(GameError::TableFull { max: MAX_SEATS })?;

    let in_round = matches!(
        table.phase,
        TablePhase::WaitingForPlayers | TablePhase::Betting
    );

    table.seats[seat_id] = Some(SeatState {
        name,
        chips: starting_chips,
        hands: Vec::new(),
        active_hand: 0,
        results: Vec::new(),
        in_round,
        has_bet: false,
        ready: false,
    });

    // If we were waiting for players, transition to betting
    if table.phase == TablePhase::WaitingForPlayers {
        table.phase = TablePhase::Betting;
        table.message = Some("Place your bets!".to_string());
    }

    Ok(seat_id)
}

/// Remove a player from the table immediately.
pub fn leave_table(table: &mut TableState, seat: SeatId, rng: &mut impl rand::Rng) {
    if seat >= MAX_SEATS || table.seats[seat].is_none() {
        return;
    }

    let was_in_round = table.seats[seat]
        .as_ref()
        .is_some_and(|p| p.in_round);

    // Check if it was this player's turn
    let was_active = matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat } if active_seat == seat
    );

    // Remove the player
    table.seats[seat] = None;

    // If no players remain at all → WaitingForPlayers
    if table.player_count() == 0 {
        reset_table(table);
        return;
    }

    // If they were in the round, check round integrity
    if was_in_round {
        // If no in-round players remain → cancel round
        if table.in_round_count() == 0 {
            reset_table(table);
            return;
        }

        // If it was their turn, advance to next seat or dealer
        if was_active {
            match table.next_active_seat(seat) {
                Some(next) => {
                    table.phase = TablePhase::PlayerTurn { active_seat: next };
                }
                None => {
                    // All remaining players done — dealer plays
                    let all_bust = all_in_round_bust(table);
                    if all_bust {
                        resolve_round_mp(table);
                    } else {
                        play_dealer_mp(table);
                    }
                }
            }
        }

        // If in Betting and all remaining in-round players have bet → deal
        if table.phase == TablePhase::Betting && table.all_bets_placed() {
            deal_round(table, rng).ok();
        }
    }
}

/// Reset the table to WaitingForPlayers state.
fn reset_table(table: &mut TableState) {
    table.phase = TablePhase::WaitingForPlayers;
    table.dealer_hand = Hand::new();
    table.message = None;
    table.deal_started = None;
    // If any players still seated, mark them not in round
    for player in table.seats.iter_mut().flatten() {
        player.in_round = false;
        player.has_bet = false;
        player.ready = false;
        player.hands.clear();
        player.active_hand = 0;
        player.results.clear();
    }
}

// ---------------------------------------------------------------------------
// Action Processing
// ---------------------------------------------------------------------------

/// Check if an action is valid for a given seat.
pub fn is_valid_table_action(
    table: &TableState,
    seat: SeatId,
    action: &TableAction,
) -> bool {
    let binding = table.seats.get(seat).and_then(|s| s.as_ref());
    let player = match &binding {
        Some(p) => p,
        None => return false,
    };

    if !player.in_round {
        return false;
    }

    match (&table.phase, action) {
        (TablePhase::Betting, TableAction::PlaceBet(_)) => !player.has_bet,
        (TablePhase::PlayerTurn { active_seat }, TableAction::Hit) => {
            *active_seat == seat
                && player
                    .active_hand()
                    .is_some_and(|h| !h.stood && !h.hand.is_bust())
        }
        (TablePhase::PlayerTurn { active_seat }, TableAction::Stand) => {
            *active_seat == seat
                && player
                    .active_hand()
                    .is_some_and(|h| !h.stood && !h.hand.is_bust())
        }
        (TablePhase::PlayerTurn { active_seat }, TableAction::DoubleDown) => {
            *active_seat == seat
                && player.active_hand().is_some_and(|h| {
                    h.hand.len() == 2
                        && !h.stood
                        && !h.hand.is_bust()
                        && player.chips >= h.bet
                })
        }
        (TablePhase::PlayerTurn { active_seat }, TableAction::Split) => {
            *active_seat == seat
                && player.active_hand().is_some_and(|h| {
                    h.hand.can_split() && player.chips >= h.bet
                })
        }
        (TablePhase::Resolution, TableAction::ReadyForNextRound) => {
            !player.ready
        }
        _ => false,
    }
}

/// Process an action from a specific seat at the table.
pub fn process_table_action(
    table: &mut TableState,
    seat: SeatId,
    action: TableAction,
    rng: &mut impl rand::Rng,
) -> Result<(), GameError> {
    if !is_valid_table_action(table, seat, &action) {
        // Return specific errors for common invalid cases
        if seat >= MAX_SEATS || table.seats[seat].is_none() {
            return Err(GameError::InvalidSeat(seat));
        }
        if let Some(player) = &table.seats[seat]
            && !player.in_round
        {
            return Err(GameError::NotInRound(seat));
        }
        if let TablePhase::PlayerTurn { active_seat } = &table.phase
            && *active_seat != seat
        {
            return Err(GameError::NotYourTurn {
                seat,
                active: *active_seat,
            });
        }
        if let TableAction::PlaceBet(_) = action
            && table.seats[seat]
                .as_ref()
                .is_some_and(|p| p.has_bet)
        {
            return Err(GameError::AlreadyBet(seat));
        }
        // Generic fallback for other validation failures
        return Err(GameError::InvalidBet(0));
    }

    match action {
        TableAction::PlaceBet(amount) => place_bet(table, seat, amount, rng),
        TableAction::Hit => hit(table, seat),
        TableAction::Stand => stand(table, seat),
        TableAction::DoubleDown => double_down(table, seat),
        TableAction::Split => split(table, seat),
        TableAction::ReadyForNextRound => ready_for_next_round(table, seat, rng),
    }
}

// ---------------------------------------------------------------------------
// Action Handlers
// ---------------------------------------------------------------------------

fn place_bet(
    table: &mut TableState,
    seat: SeatId,
    amount: u32,
    rng: &mut impl rand::Rng,
) -> Result<(), GameError> {
    if amount < 1 {
        return Err(GameError::InvalidBet(amount));
    }

    let player = table.seats[seat]
        .as_mut()
        .ok_or(GameError::InvalidSeat(seat))?;

    if amount > player.chips {
        return Err(GameError::InsufficientChips {
            have: player.chips,
            need: amount,
        });
    }

    player.chips -= amount;
    player.hands = vec![HandState::new(amount)];
    player.active_hand = 0;
    player.has_bet = true;
    player.results.clear();

    // Check if all bets are now placed
    if table.all_bets_placed() {
        deal_round(table, rng)?;
    }

    Ok(())
}

fn hit(table: &mut TableState, seat: SeatId) -> Result<(), GameError> {
    let card = table.deck.draw().ok_or(GameError::DeckEmpty)?;

    let player = table.seats[seat]
        .as_mut()
        .ok_or(GameError::InvalidSeat(seat))?;
    let hand = player
        .active_hand_mut()
        .expect("validated by is_valid_table_action");
    hand.hand.push(card);

    if hand.hand.is_bust() {
        advance_seat_hand(table, seat);
    } else if hand.hand.value() == HandValue::Value(21) {
        // Auto-stand on 21
        let player = table.seats[seat].as_mut().expect("seat exists");
        let hand = player.active_hand_mut().expect("hand exists");
        hand.stood = true;
        advance_seat_hand(table, seat);
    }

    Ok(())
}

fn stand(table: &mut TableState, seat: SeatId) -> Result<(), GameError> {
    let player = table.seats[seat]
        .as_mut()
        .ok_or(GameError::InvalidSeat(seat))?;
    let hand = player
        .active_hand_mut()
        .expect("validated by is_valid_table_action");
    hand.stood = true;

    advance_seat_hand(table, seat);
    Ok(())
}

fn double_down(table: &mut TableState, seat: SeatId) -> Result<(), GameError> {
    let player = table.seats[seat]
        .as_mut()
        .ok_or(GameError::InvalidSeat(seat))?;
    let bet = player.hands[player.active_hand].bet;
    player.chips -= bet;

    let hand = player.active_hand_mut().expect("validated");
    hand.bet *= 2;
    hand.doubled = true;

    let card = table.deck.draw().ok_or(GameError::DeckEmpty)?;
    let player = table.seats[seat].as_mut().expect("seat exists");
    let hand = player.active_hand_mut().expect("hand exists");
    hand.hand.push(card);

    advance_seat_hand(table, seat);
    Ok(())
}

fn split(table: &mut TableState, seat: SeatId) -> Result<(), GameError> {
    let player = table.seats[seat]
        .as_mut()
        .ok_or(GameError::InvalidSeat(seat))?;

    let active = player.active_hand;
    let bet = player.hands[active].bet;
    let cards = player.hands[active].hand.cards().to_vec();

    if !player.hands[active].hand.can_split() {
        return Err(GameError::CannotSplit);
    }

    player.chips -= bet;

    let mut hand1 = HandState::new(bet);
    hand1.hand.push(cards[0]);

    let mut hand2 = HandState::new(bet);
    hand2.hand.push(cards[1]);

    // Deal one card to each hand
    let c1 = table.deck.draw().ok_or(GameError::DeckEmpty)?;
    let c2 = table.deck.draw().ok_or(GameError::DeckEmpty)?;
    hand1.hand.push(c1);
    hand2.hand.push(c2);

    let player = table.seats[seat].as_mut().expect("seat exists");
    player.hands[active] = hand1;
    player.hands.insert(active + 1, hand2);

    // Split aces: one card each, auto-stand both
    if cards[0].rank == crate::game::card::Rank::Ace {
        player.hands[active].stood = true;
        player.hands[active + 1].stood = true;
        advance_seat_hand(table, seat);
    }

    Ok(())
}

fn ready_for_next_round(
    table: &mut TableState,
    seat: SeatId,
    rng: &mut impl rand::Rng,
) -> Result<(), GameError> {
    let player = table.seats[seat]
        .as_mut()
        .ok_or(GameError::InvalidSeat(seat))?;
    player.ready = true;

    if table.all_ready() {
        start_new_round(table, rng);
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Internal Helpers
// ---------------------------------------------------------------------------

/// Advance within a player's hands (for splits), then to next seat or dealer.
fn advance_seat_hand(table: &mut TableState, seat: SeatId) {
    let player = match table.seats[seat].as_mut() {
        Some(p) => p,
        None => return,
    };

    // Try to advance to next unresolved hand within this player
    let next_hand = (player.active_hand + 1..player.hands.len()).find(|&i| {
        let h = &player.hands[i];
        !h.stood && !h.hand.is_bust() && !h.doubled
    });

    if let Some(next_idx) = next_hand {
        player.active_hand = next_idx;
        return;
    }

    // All hands for this player are done — advance to next seat
    if !player.all_hands_resolved() {
        return;
    }

    match table.next_active_seat(seat) {
        Some(next_seat) => {
            table.phase = TablePhase::PlayerTurn {
                active_seat: next_seat,
            };
        }
        None => {
            // All players done — dealer plays or resolve
            let all_bust = all_in_round_bust(table);
            if all_bust {
                resolve_round_mp(table);
            } else {
                play_dealer_mp(table);
            }
        }
    }
}

/// Deal initial cards to all in-round players and the dealer.
///
/// Cards are dealt atomically, but the phase stays as `Dealing` until
/// `complete_deal()` is called (after the animation timer fires).
fn deal_round(table: &mut TableState, rng: &mut impl rand::Rng) -> Result<(), GameError> {
    table.phase = TablePhase::Dealing;

    // Reshuffle if deck is low
    if table.deck.remaining() < 15 {
        table.deck = Deck::new_shuffled(rng);
    }

    table.dealer_hand = Hand::new();

    // Collect in-round seat IDs
    let in_round_seats: Vec<SeatId> = table
        .seats
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            s.as_ref()
                .filter(|p| p.in_round)
                .map(|_| i)
        })
        .collect();

    // Deal order: one card to each player, one to dealer, repeat
    for _round in 0..2 {
        for &seat_id in &in_round_seats {
            let card = table.deck.draw().ok_or(GameError::DeckEmpty)?;
            let player = table.seats[seat_id].as_mut().expect("in-round seat exists");
            player.hands[0].hand.push(card);
        }
        let dealer_card = table.deck.draw().ok_or(GameError::DeckEmpty)?;
        table.dealer_hand.push(dealer_card);
    }

    table.deal_started = Some(std::time::Instant::now());
    Ok(())
}

/// Complete the deal after the animation finishes.
///
/// Checks for naturals and transitions phase from `Dealing` to
/// `PlayerTurn` or `Resolution`.
pub fn complete_deal(table: &mut TableState) {
    if table.phase != TablePhase::Dealing {
        return;
    }
    table.deal_started = None;

    // Check for naturals — auto-resolve any player with blackjack
    let dealer_bj = table.dealer_hand.is_blackjack();

    let in_round_seats: Vec<SeatId> = table
        .seats
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            s.as_ref()
                .filter(|p| p.in_round)
                .map(|_| i)
        })
        .collect();

    for &seat_id in &in_round_seats {
        let player = table.seats[seat_id].as_mut().expect("in-round seat exists");
        let player_bj = player.hands[0].hand.is_blackjack();
        if player_bj || dealer_bj {
            // Mark hand as stood so it's considered resolved
            player.hands[0].stood = true;
        }
    }

    // If dealer has blackjack, all hands are auto-resolved → go to resolution
    if dealer_bj {
        resolve_round_mp(table);
        return;
    }

    // Find the first seat with an unresolved hand
    match first_unresolved_seat(table) {
        Some(seat_id) => {
            table.phase = TablePhase::PlayerTurn {
                active_seat: seat_id,
            };
        }
        None => {
            // All players have naturals — skip to resolution
            resolve_round_mp(table);
        }
    }
}

/// Dealer draws to 17+.
fn play_dealer_mp(table: &mut TableState) {
    table.phase = TablePhase::DealerTurn;

    loop {
        let value = table.dealer_hand.value();
        match value {
            HandValue::Value(v) if v < DEALER_STAND_VALUE => {
                if let Some(card) = table.deck.draw() {
                    table.dealer_hand.push(card);
                } else {
                    break;
                }
            }
            _ => break,
        }
    }

    resolve_round_mp(table);
}

/// Resolve all hands against the dealer. Calculate payouts for each player.
fn resolve_round_mp(table: &mut TableState) {
    table.phase = TablePhase::Resolution;

    let dealer_value = table.dealer_hand.value();
    let dealer_bj = table.dealer_hand.is_blackjack();

    for seat in &mut table.seats {
        let player = match seat.as_mut() {
            Some(p) if p.in_round => p,
            _ => continue,
        };

        let mut results = Vec::new();

        for hand_state in &player.hands {
            let player_value = hand_state.hand.value();
            let player_bj = hand_state.hand.is_blackjack();
            let result = rules::determine_result(player_value, dealer_value, player_bj, dealer_bj);
            results.push(result);
        }

        // Apply payouts
        for (i, result) in results.iter().enumerate() {
            let bet = player.hands[i].bet;
            match result {
                RoundResult::Win => {
                    player.chips += bet * 2;
                }
                RoundResult::Blackjack => {
                    let winnings =
                        bet * rules::BLACKJACK_PAYOUT_NUM / rules::BLACKJACK_PAYOUT_DEN;
                    player.chips += bet + winnings;
                }
                RoundResult::Push => {
                    player.chips += bet;
                }
                RoundResult::Lose | RoundResult::Bust => {}
            }
        }

        player.results = results;
    }

    table.message = Some("Round complete. Press Enter for next round.".to_string());
}

/// Start a new round: reset state, mark new joiners as in-round.
fn start_new_round(table: &mut TableState, rng: &mut impl rand::Rng) {
    // Reshuffle if deck is low
    if table.deck.remaining() < 15 {
        table.deck = Deck::new_shuffled(rng);
    }

    table.dealer_hand = Hand::new();

    // All occupied seats participate in the new round
    for player in table.seats.iter_mut().flatten() {
        player.hands.clear();
        player.active_hand = 0;
        player.results.clear();
        player.in_round = true;
        player.has_bet = false;
        player.ready = false;
    }

    table.phase = TablePhase::Betting;
    table.message = Some("Place your bets!".to_string());
}

/// Find the first seat with an unresolved hand.
fn first_unresolved_seat(table: &TableState) -> Option<SeatId> {
    table
        .seats
        .iter()
        .enumerate()
        .find_map(|(i, s)| {
            s.as_ref()
                .filter(|p| p.in_round && !p.all_hands_resolved())
                .map(|_| i)
        })
}

/// Check if all in-round players have busted all hands.
fn all_in_round_bust(table: &TableState) -> bool {
    table
        .seats
        .iter()
        .filter_map(|s| s.as_ref())
        .filter(|p| p.in_round)
        .all(|p| p.hands.iter().all(|h| h.hand.is_bust()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::card::{Card, Deck, Rank, Suit};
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
        }
    }

    // -- Table creation and joining --

    #[test]
    fn test_new_table_is_waiting() {
        let table = TableState::new();
        assert_eq!(table.phase, TablePhase::WaitingForPlayers);
        assert_eq!(table.player_count(), 0);
    }

    #[test]
    fn test_join_transitions_to_betting() {
        let mut table = TableState::new();
        let seat = join_table(&mut table, "Alice".into(), 1000).unwrap();
        assert_eq!(seat, 0);
        assert_eq!(table.phase, TablePhase::Betting);
        assert_eq!(table.player_count(), 1);
        assert!(table.seats[0].as_ref().unwrap().in_round);
    }

    #[test]
    fn test_join_multiple_players() {
        let mut table = TableState::new();
        let s0 = join_table(&mut table, "Alice".into(), 1000).unwrap();
        let s1 = join_table(&mut table, "Bob".into(), 1000).unwrap();
        assert_eq!(s0, 0);
        assert_eq!(s1, 1);
        assert_eq!(table.player_count(), 2);
    }

    #[test]
    fn test_join_full_table_fails() {
        let mut table = TableState::new();
        for i in 0..MAX_SEATS {
            join_table(&mut table, format!("P{}", i), 1000).unwrap();
        }
        let err = join_table(&mut table, "Extra".into(), 1000).unwrap_err();
        assert!(matches!(err, GameError::TableFull { max: 5 }));
    }

    #[test]
    fn test_join_mid_round_not_in_round() {
        let mut table = table_with_deck(&[
            c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven),
        ]);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        // Place bet to trigger dealing (single player)
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        complete_deal(&mut table);
        assert!(matches!(table.phase, TablePhase::PlayerTurn { .. }));

        // Join mid-round
        let seat = join_table(&mut table, "Bob".into(), 1000).unwrap();
        assert!(!table.seats[seat].as_ref().unwrap().in_round);
    }

    // -- Leaving --

    #[test]
    fn test_leave_last_player_resets_table() {
        let mut table = TableState::new();
        let mut rng = test_rng();
        join_table(&mut table, "Alice".into(), 1000).unwrap();
        leave_table(&mut table, 0, &mut rng);
        assert_eq!(table.phase, TablePhase::WaitingForPlayers);
        assert_eq!(table.player_count(), 0);
    }

    #[test]
    fn test_leave_during_betting_triggers_deal() {
        // Two players: Alice bets, Bob hasn't. Bob leaves → Alice has bet, all bets placed → deal
        let deck = [
            c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven),
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        join_table(&mut table, "Bob".into(), 1000).unwrap();

        // Alice bets
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        assert_eq!(table.phase, TablePhase::Betting); // Still waiting for Bob

        // Bob leaves
        leave_table(&mut table, 1, &mut rng);
        // Now only Alice is in round and she has bet → should deal (stays Dealing until complete)
        assert_eq!(table.phase, TablePhase::Dealing);
        complete_deal(&mut table);
        assert!(matches!(table.phase, TablePhase::PlayerTurn { .. } | TablePhase::Resolution));
    }

    // -- Betting --

    #[test]
    fn test_single_player_bet_deals_immediately() {
        let deck = [
            c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven),
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();

        // Cards dealt, still in Dealing phase until complete_deal
        assert_eq!(table.phase, TablePhase::Dealing);
        let alice = table.seats[0].as_ref().unwrap();
        assert_eq!(alice.hands[0].hand.len(), 2);
        assert_eq!(alice.chips, 900);
        assert_eq!(table.dealer_hand.len(), 2);

        complete_deal(&mut table);
        assert!(matches!(table.phase, TablePhase::PlayerTurn { active_seat: 0 }));
    }

    #[test]
    fn test_two_player_betting_waits_for_both() {
        let deck = [
            // Player 0 cards, dealer cards, player 1 cards (deal order: p0, p1, d, p0, p1, d)
            c(Rank::Five), c(Rank::Eight), c(Rank::King),
            c(Rank::Six), c(Rank::Nine), c(Rank::Seven),
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        join_table(&mut table, "Bob".into(), 1000).unwrap();

        // Alice bets
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        assert_eq!(table.phase, TablePhase::Betting); // Waiting for Bob

        // Bob bets
        process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
        // Both bet → deal → Dealing (animation pending)
        assert_eq!(table.phase, TablePhase::Dealing);
        complete_deal(&mut table);
        assert!(matches!(table.phase, TablePhase::PlayerTurn { .. }));
    }

    #[test]
    fn test_bet_deducts_chips() {
        let deck = [
            c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven),
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        complete_deal(&mut table);

        assert_eq!(table.seats[0].as_ref().unwrap().chips, 900);
    }

    #[test]
    fn test_double_bet_rejected() {
        let mut table = TableState::new();
        let mut rng = test_rng();
        // Need a deck with enough cards
        table.deck = Deck::from_cards(vec![c(Rank::Two); 20]);

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        join_table(&mut table, "Bob".into(), 1000).unwrap();

        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        let err = process_table_action(&mut table, 0, TableAction::PlaceBet(50), &mut rng).unwrap_err();
        assert!(matches!(err, GameError::AlreadyBet(0)));
    }

    // -- Hit / Stand / Turn order --

    #[test]
    fn test_hit_adds_card() {
        let deck = [
            c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven),
            c(Rank::Three), // Hit card
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        complete_deal(&mut table);
        process_table_action(&mut table, 0, TableAction::Hit, &mut rng).unwrap();

        let alice = table.seats[0].as_ref().unwrap();
        assert_eq!(alice.hands[0].hand.len(), 3);
    }

    #[test]
    fn test_stand_advances_to_dealer() {
        // Single player: stand → dealer plays → resolution
        let deck = [
            c(Rank::King), c(Rank::King), c(Rank::Nine), c(Rank::Eight),
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        complete_deal(&mut table);
        process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();

        assert_eq!(table.phase, TablePhase::Resolution);
    }

    #[test]
    fn test_turn_order_advances_to_next_seat() {
        // Two players, seat 0 stands, then seat 1's turn
        let deck = [
            c(Rank::Five), c(Rank::Eight), c(Rank::King),
            c(Rank::Six), c(Rank::Nine), c(Rank::Seven),
            c(Rank::Three), // extra card for hits
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        join_table(&mut table, "Bob".into(), 1000).unwrap();

        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
        complete_deal(&mut table);

        // Should be seat 0's turn first
        assert!(matches!(table.phase, TablePhase::PlayerTurn { active_seat: 0 }));

        // Alice stands
        process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();

        // Should advance to seat 1
        assert!(matches!(table.phase, TablePhase::PlayerTurn { active_seat: 1 }));
    }

    #[test]
    fn test_wrong_seat_action_rejected() {
        let deck = [
            c(Rank::Five), c(Rank::Eight), c(Rank::King),
            c(Rank::Six), c(Rank::Nine), c(Rank::Seven),
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        join_table(&mut table, "Bob".into(), 1000).unwrap();

        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
        complete_deal(&mut table);

        // It's seat 0's turn, seat 1 tries to hit
        let err = process_table_action(&mut table, 1, TableAction::Hit, &mut rng).unwrap_err();
        assert!(matches!(err, GameError::NotYourTurn { seat: 1, active: 0 }));
    }

    // -- Natural blackjack --

    #[test]
    fn test_natural_blackjack_auto_resolves() {
        // Player: A + K = blackjack, Dealer: 7 + 9 = 16
        let deck = [
            c(Rank::Ace), c(Rank::Seven), c(Rank::King), c(Rank::Nine),
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        complete_deal(&mut table);

        assert_eq!(table.phase, TablePhase::Resolution);
        let alice = table.seats[0].as_ref().unwrap();
        assert_eq!(alice.results, vec![RoundResult::Blackjack]);
        // 1000 - 100 + 100 + 150 = 1150
        assert_eq!(alice.chips, 1150);
    }

    // -- Bust skips dealer --

    #[test]
    fn test_all_bust_skips_dealer() {
        // Player: K+Q=20, hit 5 → 25 bust. Dealer: 7+9
        let deck = [
            c(Rank::King), c(Rank::Seven), c(Rank::Queen), c(Rank::Nine),
            c(Rank::Five), // bust card
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        complete_deal(&mut table);
        process_table_action(&mut table, 0, TableAction::Hit, &mut rng).unwrap();

        assert_eq!(table.phase, TablePhase::Resolution);
        let alice = table.seats[0].as_ref().unwrap();
        assert_eq!(alice.results, vec![RoundResult::Bust]);
    }

    // -- Resolution and new round --

    #[test]
    fn test_ready_for_next_round() {
        let deck = [
            c(Rank::King), c(Rank::King), c(Rank::Nine), c(Rank::Eight),
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        complete_deal(&mut table);
        process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();

        assert_eq!(table.phase, TablePhase::Resolution);

        process_table_action(&mut table, 0, TableAction::ReadyForNextRound, &mut rng).unwrap();
        assert_eq!(table.phase, TablePhase::Betting);
        let alice = table.seats[0].as_ref().unwrap();
        assert!(!alice.has_bet);
        assert!(alice.hands.is_empty());
    }

    #[test]
    fn test_two_player_ready_waits_for_both() {
        let deck = [
            c(Rank::Five), c(Rank::Eight), c(Rank::King),
            c(Rank::Six), c(Rank::Nine), c(Rank::Seven),
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        join_table(&mut table, "Bob".into(), 1000).unwrap();

        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
        complete_deal(&mut table);

        // Both stand
        process_table_action(&mut table, 0, TableAction::Stand, &mut rng).unwrap();
        process_table_action(&mut table, 1, TableAction::Stand, &mut rng).unwrap();

        assert_eq!(table.phase, TablePhase::Resolution);

        // Alice readies, but Bob hasn't
        process_table_action(&mut table, 0, TableAction::ReadyForNextRound, &mut rng).unwrap();
        assert_eq!(table.phase, TablePhase::Resolution);

        // Bob readies
        process_table_action(&mut table, 1, TableAction::ReadyForNextRound, &mut rng).unwrap();
        assert_eq!(table.phase, TablePhase::Betting);
    }

    // -- Double down --

    #[test]
    fn test_double_down() {
        // Player: 5+6=11, double draws 9→20. Dealer: 7+8=15, draws 5→20 push
        let deck = [
            c(Rank::Five), c(Rank::Seven), c(Rank::Six), c(Rank::Eight),
            c(Rank::Nine), // double down card
            c(Rank::Five), // dealer draws
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        complete_deal(&mut table);
        process_table_action(&mut table, 0, TableAction::DoubleDown, &mut rng).unwrap();

        assert_eq!(table.phase, TablePhase::Resolution);
        let alice = table.seats[0].as_ref().unwrap();
        assert_eq!(alice.hands[0].bet, 200);
    }

    // -- Split --

    #[test]
    fn test_split_creates_two_hands() {
        let deck = [
            c(Rank::Eight), c(Rank::King), c(Rank::Eight), c(Rank::Seven),
            c(Rank::Five), // hand1 gets 8+5=13
            c(Rank::Six),  // hand2 gets 8+6=14
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        complete_deal(&mut table);
        process_table_action(&mut table, 0, TableAction::Split, &mut rng).unwrap();

        let alice = table.seats[0].as_ref().unwrap();
        assert_eq!(alice.hands.len(), 2);
        assert_eq!(alice.hands[0].hand.len(), 2);
        assert_eq!(alice.hands[1].hand.len(), 2);
        assert_eq!(alice.hands[0].bet, 100);
        assert_eq!(alice.hands[1].bet, 100);
        assert_eq!(alice.chips, 800); // 1000 - 100 - 100
    }

    // -- Leave during turn --

    #[test]
    fn test_leave_during_turn_advances() {
        let deck = [
            c(Rank::Five), c(Rank::Eight), c(Rank::King),
            c(Rank::Six), c(Rank::Nine), c(Rank::Seven),
        ];
        let mut table = table_with_deck(&deck);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        join_table(&mut table, "Bob".into(), 1000).unwrap();

        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        process_table_action(&mut table, 1, TableAction::PlaceBet(50), &mut rng).unwrap();
        complete_deal(&mut table);

        assert!(matches!(table.phase, TablePhase::PlayerTurn { active_seat: 0 }));

        // Alice (active) leaves
        leave_table(&mut table, 0, &mut rng);

        // Should advance to Bob's turn
        assert!(matches!(table.phase, TablePhase::PlayerTurn { active_seat: 1 }));
    }

    // -- Validation --

    #[test]
    fn test_insufficient_chips_bet_rejected() {
        let mut table = table_with_deck(&[]);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 50).unwrap();
        let err = process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap_err();
        assert!(matches!(err, GameError::InsufficientChips { have: 50, need: 100 }));
    }

    #[test]
    fn test_zero_bet_rejected() {
        let mut table = table_with_deck(&[]);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        let err = process_table_action(&mut table, 0, TableAction::PlaceBet(0), &mut rng).unwrap_err();
        assert!(matches!(err, GameError::InvalidBet(0)));
    }

    // -- Deal animation state --

    #[test]
    fn test_deal_sets_deal_started() {
        let mut table = table_with_deck(&[
            c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven),
        ]);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();

        assert_eq!(table.phase, TablePhase::Dealing);
        assert!(table.deal_started.is_some(), "deal_started should be set after dealing");
    }

    #[test]
    fn test_complete_deal_clears_deal_started() {
        let mut table = table_with_deck(&[
            c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven),
        ]);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        assert!(table.deal_started.is_some());

        complete_deal(&mut table);
        assert!(table.deal_started.is_none(), "deal_started should be cleared after complete_deal");
        assert!(matches!(table.phase, TablePhase::PlayerTurn { .. }));
    }

    #[test]
    fn test_complete_deal_noop_when_not_dealing() {
        let mut table = table_with_deck(&[]);
        join_table(&mut table, "Alice".into(), 1000).unwrap();
        assert_eq!(table.phase, TablePhase::Betting);

        complete_deal(&mut table);
        assert_eq!(table.phase, TablePhase::Betting, "complete_deal should be no-op when not Dealing");
        assert!(table.deal_started.is_none());
    }

    #[test]
    fn test_reset_table_clears_deal_started() {
        let mut table = table_with_deck(&[
            c(Rank::Five), c(Rank::King), c(Rank::Six), c(Rank::Seven),
        ]);
        let mut rng = test_rng();

        join_table(&mut table, "Alice".into(), 1000).unwrap();
        process_table_action(&mut table, 0, TableAction::PlaceBet(100), &mut rng).unwrap();
        assert!(table.deal_started.is_some());

        // Leaving as last player triggers reset_table
        leave_table(&mut table, 0, &mut rng);
        assert!(table.deal_started.is_none(), "reset_table should clear deal_started");
    }
}
