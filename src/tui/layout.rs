use ratatui::layout::{Constraint, Direction, Layout, Rect};

use crate::game::table::SeatId;

/// Layout areas for the game screen.
pub struct GameLayout {
    /// Area for the dealer's cards and value.
    pub dealer_area: Rect,
    /// Area for the player's cards and value.
    pub player_area: Rect,
    /// Area for available actions / controls.
    pub controls_area: Rect,
    /// Area for status messages and round results.
    pub status_area: Rect,
    /// Area for chip count and bet display.
    pub chips_area: Rect,
}

/// Compute layout areas for the game screen.
///
/// Layout (top to bottom):
/// - Status bar (3 lines)
/// - Dealer area (12 lines: label + 10 card pixel rows + padding)
/// - Player area (12 lines: label + 10 card pixel rows + padding)
/// - Controls area (3 lines)
/// - Chips bar (1 line)
pub fn compute_layout(area: Rect) -> GameLayout {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),   // status area
            Constraint::Length(12),  // dealer area
            Constraint::Length(12),  // player area
            Constraint::Length(3),   // controls area
            Constraint::Length(1),   // chips bar
            Constraint::Min(0),     // remaining space (unused)
        ])
        .split(area);

    GameLayout {
        status_area: chunks[0],
        dealer_area: chunks[1],
        player_area: chunks[2],
        controls_area: chunks[3],
        chips_area: chunks[4],
    }
}

/// Layout areas for the multiplayer table screen.
pub struct TableLayout {
    /// Area for status messages and phase info.
    pub status_area: Rect,
    /// Area for the dealer's cards.
    pub dealer_area: Rect,
    /// Player slot areas, keyed by seat ID.
    pub player_slots: Vec<(SeatId, Rect)>,
    /// Area for available actions / controls.
    pub controls_area: Rect,
    /// Area for chip count and bet display.
    pub chips_area: Rect,
}

/// Compute the multiplayer table layout.
///
/// `occupied_seats` is a slice of `(seat_id, is_this_player)` tuples for
/// seats that have a player. Empty seats are not allocated space.
///
/// The vertical structure matches the single-player layout:
/// - Status bar (3 rows)
/// - Dealer area (12 rows)
/// - Player area (12 rows) — split horizontally into equal-width slots
/// - Controls area (3 rows)
/// - Chips bar (1 row)
pub fn compute_table_layout(
    area: Rect,
    occupied_seats: &[(SeatId, bool)],
) -> TableLayout {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),  // status
            Constraint::Length(12), // dealer
            Constraint::Length(12), // players
            Constraint::Length(3),  // controls
            Constraint::Length(1),  // chips
            Constraint::Min(0),    // unused remainder
        ])
        .split(area);

    let player_area = chunks[2];
    let num_seats = occupied_seats.len().max(1);

    let constraints: Vec<Constraint> = (0..num_seats)
        .map(|_| Constraint::Ratio(1, num_seats as u32))
        .collect();

    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(constraints)
        .split(player_area);

    let player_slots: Vec<(SeatId, Rect)> = occupied_seats
        .iter()
        .enumerate()
        .map(|(i, &(seat_id, _))| (seat_id, columns[i]))
        .collect();

    TableLayout {
        status_area: chunks[0],
        dealer_area: chunks[1],
        player_slots,
        controls_area: chunks[3],
        chips_area: chunks[4],
    }
}
