use ratatui::layout::{Constraint, Direction, Layout, Rect};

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
