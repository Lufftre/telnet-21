use ratatui::layout::Rect;
use ratatui::Frame;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::game::hand::HandValue;
use crate::game::state::{GamePhase, GameState};
use crate::game::table::{SeatId, TablePhase, TableState};
use crate::tui::layout::{compute_layout, compute_table_layout};
use crate::tui::widgets::{ChipDisplay, HandWidget, PlayerSlotWidget};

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
    let face_down = if matches!(table.phase, TablePhase::PlayerTurn { .. }) && cards.len() >= 2 {
        vec![1] // Hide the hole card
    } else {
        vec![]
    };

    let value = if face_down.is_empty() {
        table.dealer_hand.value()
    } else {
        HandValue::Value(cards.first().map_or(0, |c| c.rank.value()))
    };

    let widget = HandWidget::new("Dealer", cards, value).face_down(face_down);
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

    let (cards, value, hand_count, active_hand_idx) = if seat.hands.is_empty() {
        (&[] as &[_], HandValue::Value(0), 0, 0)
    } else {
        let idx = seat.active_hand.min(seat.hands.len() - 1);
        let hand = &seat.hands[idx];
        (
            hand.hand.cards(),
            hand.hand.value(),
            seat.hands.len(),
            idx,
        )
    };

    let bet: u32 = seat.hands.iter().map(|h| h.bet).sum();
    let status = compute_seat_status(&table.phase, seat, is_active);

    let widget = PlayerSlotWidget::new(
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
    );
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
        TablePhase::PlayerTurn { active_seat } => {
            if *active_seat == my_seat {
                let my_state = &table.seats[my_seat];
                let mut acts = vec!["(h)it", "(s)tand"];
                if let Some(seat) = my_state
                    && let Some(h) = seat.active_hand()
                {
                    if h.hand.len() == 2 && seat.chips >= h.bet {
                        acts.push("(d)ouble");
                    }
                    if h.hand.can_split() && seat.chips >= h.bet {
                        acts.push("(p)split");
                    }
                }
                acts.push("(q)uit");
                acts.join(" | ")
            } else {
                let name = table.seats[*active_seat]
                    .as_ref()
                    .map(|s| s.name.as_str())
                    .unwrap_or("???");
                format!("Waiting for {name}...")
            }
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
