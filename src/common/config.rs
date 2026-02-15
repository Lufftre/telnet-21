use std::net::SocketAddr;

/// Server configuration for the blackjack game.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Address to bind the TCP listener to.
    pub bind_addr: SocketAddr,
    /// Maximum number of simultaneous connections.
    pub max_connections: usize,
    /// Number of chips each player starts with.
    pub starting_chips: u32,
    /// Minimum allowed bet.
    pub min_bet: u32,
    /// Maximum allowed bet.
    pub max_bet: u32,
    /// Maximum number of seats per table.
    pub max_seats: usize,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: ([0, 0, 0, 0], 4000).into(),
            max_connections: 100,
            starting_chips: 1000,
            min_bet: 5,
            max_bet: 500,
            max_seats: 5,
        }
    }
}
