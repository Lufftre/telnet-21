use ratatui::Frame;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::game::hand::HandValue;
use crate::game::state::{GamePhase, GameState};
use crate::tui::layout::compute_layout;
use crate::tui::widgets::{ChipDisplay, HandWidget};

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
