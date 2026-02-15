use std::time::{Duration, Instant};

use ratatui::layout::Rect;
use ratatui::Frame;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use crate::game::hand::HandValue;
use crate::game::state::{GamePhase, GameState};
use crate::game::table::{HitAnim, HitTarget, SeatId, TablePhase, TableState};
use crate::tui::card_render::{
    CARD_H, DEAL_ANIM_DURATION, DEAL_CARD_SLIDE, FLIP_ANIM_DURATION,
};
use crate::tui::layout::{compute_layout, compute_table_layout};
use crate::tui::widgets::{BettingModal, ChipDisplay, HandWidget, PlayerSlotWidget};

/// Render the full game state to a ratatui frame.
pub fn render_game(frame: &mut Frame, state: &GameState, bet_input: &str) {
    let layout = compute_layout(frame.area());

    // Status area — messages and phase info
    render_status(frame, &layout.status_area, state, bet_input);

    // Dealer area
    render_dealer(frame, &layout.dealer_area, state);

    // Player area
    render_player(frame, &layout.player_area, state);

    // Controls area
    render_controls(frame, &layout.controls_area, state, bet_input);

    // Chips area
    let current_bet = state
        .player
        .hands
        .iter()
        .map(|h| h.bet)
        .sum::<u32>();
    let chip_display = ChipDisplay::new(state.player.chips, current_bet);
    frame.render_widget(chip_display, layout.chips_area);
}

/// Render the status bar at the top.
fn render_status(
    frame: &mut Frame,
    area: &ratatui::layout::Rect,
    state: &GameState,
    bet_input: &str,
) {
    let msg = match &state.phase {
        GamePhase::Betting => {
            if bet_input.is_empty() {
                state
                    .message
                    .clone()
                    .unwrap_or_else(|| "Place your bet!".to_string())
            } else {
                format!("Bet: ${bet_input}_")
            }
        }
        _ => state
            .message
            .clone()
            .unwrap_or_default(),
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Blackjack ");
    let paragraph = Paragraph::new(Line::from(Span::styled(
        msg,
        Style::default().fg(Color::Cyan),
    )))
    .block(block);
    frame.render_widget(paragraph, *area);
}

/// Render the dealer's hand.
fn render_dealer(frame: &mut Frame, area: &ratatui::layout::Rect, state: &GameState) {
    let cards = state.dealer_hand.cards();
    let face_down = if state.phase == GamePhase::PlayerTurn && cards.len() >= 2 {
        vec![1] // Hide the second card (hole card)
    } else {
        vec![]
    };

    // Calculate displayed value
    let value = if face_down.is_empty() {
        state.dealer_hand.value()
    } else {
        // Only show value of the visible card
        HandValue::Value(cards.first().map_or(0, |c| c.rank.value()))
    };

    let widget = HandWidget::new("Dealer", cards, value).face_down(face_down);
    frame.render_widget(widget, *area);
}

/// Render the player's hand(s).
fn render_player(frame: &mut Frame, area: &ratatui::layout::Rect, state: &GameState) {
    if state.player.hands.is_empty() {
        let widget = HandWidget::new("Your Hand", &[], HandValue::Value(0));
        frame.render_widget(widget, *area);
        return;
    }

    if state.player.hands.len() == 1 {
        let hand = &state.player.hands[0];
        let widget = HandWidget::new("Your Hand", hand.hand.cards(), hand.hand.value())
            .highlight(true);
        frame.render_widget(widget, *area);
    } else {
        // Multiple hands (split) — render the active one
        let active = state.player.active_hand;
        let hand = &state.player.hands[active];
        let label = format!("Hand {} of {}", active + 1, state.player.hands.len());
        let widget = HandWidget::new(&label, hand.hand.cards(), hand.hand.value())
            .highlight(true);
        frame.render_widget(widget, *area);
    }
}

/// Render the controls/action hints.
fn render_controls(
    frame: &mut Frame,
    area: &ratatui::layout::Rect,
    state: &GameState,
    bet_input: &str,
) {
    let actions = match &state.phase {
        GamePhase::Betting => {
            if bet_input.is_empty() {
                "Type your bet amount, then press Enter".to_string()
            } else {
                format!("Enter: confirm bet (${bet_input}) | Backspace: delete | q: quit")
            }
        }
        GamePhase::PlayerTurn => {
            let mut actions = vec!["(h)it", "(s)tand"];
            if state
                .player
                .active_hand()
                .is_some_and(|h| h.hand.len() == 2 && state.player.chips >= h.bet)
            {
                actions.push("(d)ouble");
            }
            if state
                .player
                .active_hand()
                .is_some_and(|h| h.hand.can_split() && state.player.chips >= h.bet)
            {
                actions.push("(p)split");
            }
            actions.push("(q)uit");
            actions.join(" | ")
        }
        GamePhase::Resolution => "Enter: new round | q: quit".to_string(),
        GamePhase::Dealing | GamePhase::DealerTurn => "Dealing...".to_string(),
    };

    let block = Block::default().borders(Borders::TOP);
    let paragraph = Paragraph::new(Line::from(Span::styled(
        actions,
        Style::default().fg(Color::DarkGray),
    )))
    .block(block);
    frame.render_widget(paragraph, *area);
}

// ── Multiplayer table rendering ─────────────────────────────────────────────

/// Render the multiplayer table state to a ratatui frame.
pub fn render_table(
    frame: &mut Frame,
    table: &TableState,
    my_seat: SeatId,
    bet_input: &str,
) {
    let occupied_seats: Vec<(SeatId, bool)> = table
        .occupied_seats()
        .map(|(id, _)| (id, id == my_seat))
        .collect();

    let layout = compute_table_layout(frame.area(), &occupied_seats);

    render_table_status(frame, &layout.status_area, table, my_seat, bet_input);
    render_table_dealer(frame, &layout.dealer_area, table);

    for &(seat_id, slot_area) in &layout.player_slots {
        if let Some(seat) = &table.seats[seat_id] {
            render_player_slot(frame, slot_area, table, seat_id, seat, my_seat);
        }
    }

    render_table_controls(frame, &layout.controls_area, table, my_seat, bet_input);

    if let Some(my_state) = &table.seats[my_seat] {
        let current_bet: u32 = my_state.hands.iter().map(|h| h.bet).sum();
        let chip_display = ChipDisplay::new(my_state.chips, current_bet);
        frame.render_widget(chip_display, layout.chips_area);
    }
}

/// Compute a centered rectangle within an area.
fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width.min(area.width),
        height.min(area.height),
    )
}

/// Render the betting modal as a centered overlay.
pub fn render_betting_modal(
    frame: &mut Frame,
    area: Rect,
    chips: u32,
    bet_input: &str,
    min_bet: u32,
    max_bet: u32,
) {
    let modal = centered_rect(28, 9, area);
    frame.render_widget(Clear, modal);
    frame.render_widget(BettingModal::new(chips, bet_input, min_bet, max_bet), modal);
}

/// Render the status bar for the multiplayer table.
fn render_table_status(
    frame: &mut Frame,
    area: &Rect,
    table: &TableState,
    my_seat: SeatId,
    bet_input: &str,
) {
    let msg = if let Some(ref m) = table.message {
        // Use explicit message if present, but override during bet input
        if matches!(table.phase, TablePhase::Betting) && !bet_input.is_empty() {
            let my_bet_pending = table.seats[my_seat]
                .as_ref()
                .is_some_and(|s| !s.has_bet);
            if my_bet_pending {
                format!("Bet: ${bet_input}_")
            } else {
                m.clone()
            }
        } else {
            m.clone()
        }
    } else {
        match &table.phase {
            TablePhase::WaitingForPlayers => {
                format!(
                    "Waiting for players... ({}/5 seated)",
                    table.player_count()
                )
            }
            TablePhase::Betting => {
                let my_bet_pending = table.seats[my_seat]
                    .as_ref()
                    .is_some_and(|s| !s.has_bet);
                if my_bet_pending {
                    if bet_input.is_empty() {
                        "Place your bet!".to_string()
                    } else {
                        format!("Bet: ${bet_input}_")
                    }
                } else {
                    "Waiting for others to bet...".to_string()
                }
            }
            TablePhase::Dealing => "Dealing cards...".to_string(),
            TablePhase::PlayerTurn { active_seat } => {
                if *active_seat == my_seat {
                    "Your turn!".to_string()
                } else {
                    let name = table.seats[*active_seat]
                        .as_ref()
                        .map(|s| s.name.as_str())
                        .unwrap_or("???");
                    format!("Waiting for {name}...")
                }
            }
            TablePhase::DealerTurn => "Dealer's turn...".to_string(),
            TablePhase::Resolution => "Round over. Press Enter for next round.".to_string(),
        }
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Blackjack ");
    let paragraph = Paragraph::new(Line::from(Span::styled(
        msg,
        Style::default().fg(Color::Cyan),
    )))
    .block(block);
    frame.render_widget(paragraph, *area);
}

/// Render the dealer's hand for the multiplayer table.
fn render_table_dealer(frame: &mut Frame, area: &Rect, table: &TableState) {
    let cards = table.dealer_hand.cards();

    // Flip animation state
    let flip_progress = table.flip_anim.map(|started| {
        (started.elapsed().as_secs_f32() / FLIP_ANIM_DURATION.as_secs_f32()).min(1.0)
    });

    // Face-down logic: hide hole card during PlayerTurn and Dealing.
    // During flip animation, the flip renderer handles the hole card.
    let face_down = if table.flip_anim.is_some() && cards.len() >= 2 {
        vec![] // Flip renderer handles card 1
    } else if matches!(
        table.phase,
        TablePhase::PlayerTurn { .. } | TablePhase::Dealing
    ) && cards.len() >= 2
    {
        vec![1] // Hide the hole card
    } else {
        vec![]
    };

    // Value: during flip (first half), show only first card's value
    let value = if let Some(progress) = flip_progress {
        if progress < 0.5 {
            HandValue::Value(cards.first().map_or(0, |c| c.rank.value()))
        } else {
            table.dealer_hand.value()
        }
    } else if !face_down.is_empty() {
        HandValue::Value(cards.first().map_or(0, |c| c.rank.value()))
    } else {
        table.dealer_hand.value()
    };

    // Soft indicator: only when full hand is visible
    let is_soft = face_down.is_empty()
        && !flip_progress.is_some_and(|p| p < 0.5)
        && table.dealer_hand.is_soft();

    let mut widget = HandWidget::new("Dealer", cards, value)
        .face_down(face_down)
        .soft(is_soft);

    // Flip animation for hole card
    if let Some(progress) = flip_progress
        && cards.len() >= 2
    {
        widget = widget.flip_card(1, progress);
    }

    // Deal animation: compute Y offsets for the dealer's cards
    if let Some(deal_started) = table.deal_started {
        let in_round_count = table.in_round_count();
        let total_cards = 2 * (in_round_count + 1);
        // Dealer's sequence indices: card 0 = num_in_round, card 1 = 2*num_in_round+1
        let seq_indices = vec![in_round_count, 2 * in_round_count + 1];
        widget = widget.y_offsets(deal_y_offsets(deal_started, total_cards, &seq_indices));
    }

    // Hit animation Y offset for dealer draw cards
    if let Some(ref hit) = table.hit_anim
        && hit.target == HitTarget::Dealer
    {
        widget = widget.y_offsets(compute_hit_y_offsets(hit, cards.len()));
    }

    frame.render_widget(widget, *area);
}

/// Render a single player's slot.
fn render_player_slot(
    frame: &mut Frame,
    area: Rect,
    table: &TableState,
    seat_id: SeatId,
    seat: &crate::game::table::SeatState,
    my_seat: SeatId,
) {
    let is_self = seat_id == my_seat;
    let is_active = matches!(
        table.phase,
        TablePhase::PlayerTurn { active_seat } if active_seat == seat_id
    );

    let (cards, value, hand_count, active_hand_idx, is_soft) = if seat.hands.is_empty() {
        (&[] as &[_], HandValue::Value(0), 0, 0, false)
    } else {
        let idx = seat.active_hand.min(seat.hands.len() - 1);
        let hand = &seat.hands[idx];
        (
            hand.hand.cards(),
            hand.hand.value(),
            seat.hands.len(),
            idx,
            hand.hand.is_soft(),
        )
    };

    let bet: u32 = seat.hands.iter().map(|h| h.bet).sum();
    let hand_bets: Vec<u32> = seat.hands.iter().map(|h| h.bet).collect();
    let status = compute_seat_status(&table.phase, seat, is_active);

    let mut widget = PlayerSlotWidget::new(
        &seat.name,
        cards,
        value,
        bet,
        &seat.results,
        is_self,
        is_active,
        seat.has_bet,
        &status,
        hand_count,
        active_hand_idx,
    )
    .soft(is_soft)
    .hand_bets(hand_bets);

    // Deal animation: compute Y offsets for this player's cards
    if let Some(deal_started) = table.deal_started {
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
        let in_round_count = in_round_seats.len();
        let total_cards = 2 * (in_round_count + 1);

        if let Some(pos) = in_round_seats.iter().position(|&id| id == seat_id) {
            // Card 0 seq = pos, Card 1 seq = (num_in_round + 1) + pos
            let seq_indices = vec![pos, in_round_count + 1 + pos];
            widget = widget.y_offsets(deal_y_offsets(deal_started, total_cards, &seq_indices));
        }
    }

    // Hit animation: slide in the newest card for this player
    if table.deal_started.is_none()
        && let Some(ref hit) = table.hit_anim
        && hit.target == HitTarget::Player(seat_id)
    {
        let n = if seat.hands.is_empty() {
            0
        } else {
            let idx = seat.active_hand.min(seat.hands.len() - 1);
            seat.hands[idx].hand.len()
        };
        widget = widget.y_offsets(compute_hit_y_offsets(hit, n));
    }

    frame.render_widget(widget, area);
}

/// Compute phase-specific status text for a seat.
fn compute_seat_status(phase: &TablePhase, seat: &crate::game::table::SeatState, is_active: bool) -> String {
    if !seat.in_round {
        return "Watching".to_string();
    }
    match phase {
        TablePhase::Betting => {
            if seat.has_bet {
                "Ready".to_string()
            } else {
                "Betting...".to_string()
            }
        }
        TablePhase::PlayerTurn { .. } => {
            if is_active {
                "Playing".to_string()
            } else {
                String::new()
            }
        }
        TablePhase::Resolution => {
            if seat.ready {
                "Ready".to_string()
            } else {
                String::new()
            }
        }
        _ => String::new(),
    }
}

/// Compute per-card Y offsets from an elapsed duration.
///
/// Each card slides in from above over `DEAL_CARD_SLIDE`, staggered so
/// the entire sequence fits within `DEAL_ANIM_DURATION`.
pub(crate) fn compute_deal_offsets(
    elapsed: Duration,
    total_cards: usize,
    sequence_indices: &[usize],
) -> Vec<i32> {
    let stagger = if total_cards <= 1 {
        DEAL_ANIM_DURATION
    } else {
        (DEAL_ANIM_DURATION - DEAL_CARD_SLIDE) / (total_cards as u32 - 1)
    };

    sequence_indices
        .iter()
        .map(|&seq| {
            let card_start = stagger * seq as u32;
            let progress = if elapsed < card_start {
                0.0
            } else {
                ((elapsed - card_start).as_secs_f32() / DEAL_CARD_SLIDE.as_secs_f32()).min(1.0)
            };
            -((CARD_H as f32 * (1.0 - progress)) as i32)
        })
        .collect()
}

/// Compute per-card Y offsets for the deal animation from a start timestamp.
fn deal_y_offsets(
    deal_started: Instant,
    total_cards: usize,
    sequence_indices: &[usize],
) -> Vec<i32> {
    compute_deal_offsets(deal_started.elapsed(), total_cards, sequence_indices)
}

/// Compute per-card Y offsets for a hit animation.
///
/// Only the animated card slides in from above; all others are at y=0.
fn compute_hit_y_offsets(hit_anim: &HitAnim, num_cards: usize) -> Vec<i32> {
    let progress =
        (hit_anim.started.elapsed().as_secs_f32() / DEAL_CARD_SLIDE.as_secs_f32()).min(1.0);
    let offset = -((CARD_H as f32 * (1.0 - progress)) as i32);
    let mut offsets = vec![0i32; num_cards];
    if hit_anim.card_index < num_cards {
        offsets[hit_anim.card_index] = offset;
    }
    offsets
}

/// Render the controls for the multiplayer table.
fn render_table_controls(
    frame: &mut Frame,
    area: &Rect,
    table: &TableState,
    my_seat: SeatId,
    bet_input: &str,
) {
    let actions = match &table.phase {
        TablePhase::WaitingForPlayers => "Waiting for players...".to_string(),
        TablePhase::Betting => {
            let my_bet_pending = table.seats[my_seat]
                .as_ref()
                .is_some_and(|s| !s.has_bet);
            if !my_bet_pending {
                "Waiting for other players to bet...".to_string()
            } else if bet_input.is_empty() {
                "Type your bet amount, then press Enter | (q)uit".to_string()
            } else {
                format!("Enter: confirm bet (${bet_input}) | Backspace: delete | (q)uit")
            }
        }
        TablePhase::PlayerTurn { active_seat } if *active_seat == my_seat => {
            // Button-style action rendering for active player
            let key_style = Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD);
            let label_style = Style::default().fg(Color::White);
            let gap = Span::raw("  ");

            let mut spans: Vec<Span> = vec![
                Span::styled(" H ", key_style),
                Span::styled(" Hit", label_style),
                gap.clone(),
                Span::styled(" S ", key_style),
                Span::styled(" Stand", label_style),
            ];

            if let Some(seat) = &table.seats[my_seat]
                && let Some(h) = seat.active_hand()
            {
                if h.hand.len() == 2 && seat.chips >= h.bet {
                    spans.push(gap.clone());
                    spans.push(Span::styled(" D ", key_style));
                    spans.push(Span::styled(" Double", label_style));
                }
                if h.hand.can_split() && seat.chips >= h.bet {
                    spans.push(gap.clone());
                    spans.push(Span::styled(" P ", key_style));
                    spans.push(Span::styled(" Split", label_style));
                }
            }

            let block = Block::default().borders(Borders::TOP);
            let paragraph = Paragraph::new(Line::from(spans)).block(block);
            frame.render_widget(paragraph, *area);
            return;
        }
        TablePhase::PlayerTurn { active_seat } => {
            let name = table.seats[*active_seat]
                .as_ref()
                .map(|s| s.name.as_str())
                .unwrap_or("???");
            format!("Waiting for {name}...")
        }
        TablePhase::DealerTurn | TablePhase::Dealing => "Dealer is playing...".to_string(),
        TablePhase::Resolution => {
            let my_ready = table.seats[my_seat]
                .as_ref()
                .is_some_and(|s| s.ready);
            if my_ready {
                "Waiting for other players... | (q)uit".to_string()
            } else {
                "Enter: next round | (q)uit".to_string()
            }
        }
    };

    let block = Block::default().borders(Borders::TOP);
    let paragraph = Paragraph::new(Line::from(Span::styled(
        actions,
        Style::default().fg(Color::DarkGray),
    )))
    .block(block);
    frame.render_widget(paragraph, *area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::card_render::CARD_H;

    #[test]
    fn test_deal_offsets_at_zero_all_cards_above() {
        let offsets = compute_deal_offsets(Duration::ZERO, 4, &[0, 1, 2, 3]);
        for &off in &offsets {
            assert_eq!(off, -CARD_H, "at t=0 all cards should be fully above");
        }
    }

    #[test]
    fn test_deal_offsets_after_animation_all_cards_landed() {
        let elapsed = Duration::from_millis(600); // > 500ms
        let offsets = compute_deal_offsets(elapsed, 4, &[0, 1, 2, 3]);
        for &off in &offsets {
            assert_eq!(off, 0, "after animation all cards should be at y=0");
        }
    }

    #[test]
    fn test_deal_offsets_cards_stagger_in_order() {
        // Mid-animation: card 0 should be closer to 0 than card 3
        let elapsed = Duration::from_millis(200);
        let offsets = compute_deal_offsets(elapsed, 4, &[0, 3]);
        assert!(
            offsets[0] > offsets[1],
            "card 0 (seq=0) should be closer to landed than card 1 (seq=3): {} vs {}",
            offsets[0],
            offsets[1]
        );
    }

    #[test]
    fn test_deal_offsets_single_card_no_divide_by_zero() {
        // total_cards=1 should not panic and card slides over DEAL_ANIM_DURATION
        let offsets = compute_deal_offsets(Duration::ZERO, 1, &[0]);
        assert_eq!(offsets, vec![-CARD_H]);

        let offsets = compute_deal_offsets(DEAL_ANIM_DURATION, 1, &[0]);
        assert_eq!(offsets, vec![0]);
    }

    #[test]
    fn test_deal_offsets_progress_clamped() {
        // Well past animation end — offsets should still be 0, not positive
        let elapsed = Duration::from_secs(5);
        let offsets = compute_deal_offsets(elapsed, 4, &[0, 1, 2, 3]);
        for &off in &offsets {
            assert_eq!(off, 0, "offsets should be clamped at 0");
        }
    }

    #[test]
    fn test_deal_offsets_mid_slide_partial_offset() {
        // For card seq=0 with 4 total cards:
        // stagger = (500 - 120) / 3 = 126ms
        // card_start = 0ms
        // At elapsed = 60ms (half of DEAL_CARD_SLIDE=120ms), progress ≈ 0.5
        // offset ≈ -(CARD_H * 0.5)
        let elapsed = Duration::from_millis(60);
        let offsets = compute_deal_offsets(elapsed, 4, &[0]);
        let expected = -(CARD_H / 2);
        assert!(
            (offsets[0] - expected).abs() <= 1,
            "mid-slide offset should be ~-{}: got {}",
            CARD_H / 2,
            offsets[0]
        );
    }

    // ── Hit Y-offset tests ───────────────────────────────────────────────────

    #[test]
    fn test_hit_y_offsets_only_animated_card_nonzero() {
        let hit = HitAnim {
            started: Instant::now(),
            target: HitTarget::Player(0),
            card_index: 2,
        };
        let offsets = compute_hit_y_offsets(&hit, 5);
        assert_eq!(offsets.len(), 5);
        assert_eq!(offsets[0], 0);
        assert_eq!(offsets[1], 0);
        assert_eq!(offsets[3], 0);
        assert_eq!(offsets[4], 0);
        assert!(offsets[2] <= 0, "animated card offset should be <= 0");
    }

    #[test]
    fn test_hit_y_offsets_fresh_anim_starts_above() {
        let hit = HitAnim {
            started: Instant::now(),
            target: HitTarget::Dealer,
            card_index: 0,
        };
        let offsets = compute_hit_y_offsets(&hit, 3);
        assert!(
            offsets[0] <= -(CARD_H - 1),
            "fresh hit_anim should start near -CARD_H: got {}",
            offsets[0]
        );
    }

    #[test]
    fn test_hit_y_offsets_out_of_range_index_safe() {
        let hit = HitAnim {
            started: Instant::now(),
            target: HitTarget::Player(0),
            card_index: 10,
        };
        let offsets = compute_hit_y_offsets(&hit, 3);
        assert_eq!(offsets, vec![0, 0, 0], "out-of-range index should produce all zeros");
    }

    // ── centered_rect tests ─────────────────────────────────────────────────

    #[test]
    fn test_centered_rect_basic() {
        let area = Rect::new(0, 0, 80, 40);
        let result = centered_rect(28, 9, area);
        assert_eq!(result.width, 28);
        assert_eq!(result.height, 9);
        assert_eq!(result.x, (80 - 28) / 2);
        assert_eq!(result.y, (40 - 9) / 2);
    }

    #[test]
    fn test_centered_rect_area_smaller_than_requested() {
        let area = Rect::new(0, 0, 10, 5);
        let result = centered_rect(28, 9, area);
        assert_eq!(result.width, 10, "width should be clamped to area width");
        assert_eq!(result.height, 5, "height should be clamped to area height");
        assert_eq!(result.x, 0);
        assert_eq!(result.y, 0);
    }

    #[test]
    fn test_centered_rect_exact_fit() {
        let area = Rect::new(0, 0, 28, 9);
        let result = centered_rect(28, 9, area);
        assert_eq!(result.x, 0);
        assert_eq!(result.y, 0);
        assert_eq!(result.width, 28);
        assert_eq!(result.height, 9);
    }

    #[test]
    fn test_centered_rect_with_offset_area() {
        let area = Rect::new(10, 5, 80, 40);
        let result = centered_rect(28, 9, area);
        assert_eq!(result.x, 10 + (80 - 28) / 2);
        assert_eq!(result.y, 5 + (40 - 9) / 2);
        assert_eq!(result.width, 28);
        assert_eq!(result.height, 9);
    }
}
