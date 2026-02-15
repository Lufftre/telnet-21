use std::sync::Arc;
use std::time::Duration;

use rand::SeedableRng;
use tokio::sync::{mpsc, oneshot, watch};

use crate::common::config::ServerConfig;
use crate::game::table::{
    complete_deal, join_table, leave_table, process_table_action, SeatId, TableAction,
    TablePhase, TableState,
};
use crate::tui::card_render::DEAL_ANIM_DURATION;

/// Commands sent from sessions to the table actor.
pub enum TableCommand {
    /// Player wants to join the table.
    Join {
        name: String,
        respond: oneshot::Sender<Result<JoinResult, JoinError>>,
    },
    /// Player leaves (disconnect or quit).
    Leave { seat: SeatId },
    /// Player performs an in-game action.
    Action { seat: SeatId, action: TableAction },
}

/// Result of a successful join.
pub struct JoinResult {
    pub seat: SeatId,
}

/// Errors when joining a table.
#[derive(Debug)]
pub enum JoinError {
    TableFull,
}

/// Handle for sessions to communicate with the table actor.
///
/// Cheaply cloneable — each session holds its own clone.
#[derive(Clone)]
pub struct TableHandle {
    command_tx: mpsc::Sender<TableCommand>,
    state_rx: watch::Receiver<Arc<TableState>>,
}

impl TableHandle {
    /// Send a command to the table actor.
    pub async fn send(
        &self,
        cmd: TableCommand,
    ) -> Result<(), mpsc::error::SendError<TableCommand>> {
        self.command_tx.send(cmd).await
    }

    /// Subscribe to table state changes. Returns a new receiver.
    pub fn subscribe(&self) -> watch::Receiver<Arc<TableState>> {
        self.state_rx.clone()
    }

    /// Get the current table state snapshot.
    pub fn current_state(&self) -> Arc<TableState> {
        self.state_rx.borrow().clone()
    }
}

/// Spawn the table actor. Returns a handle for sessions.
pub fn spawn_table_actor(config: ServerConfig) -> TableHandle {
    let (cmd_tx, cmd_rx) = mpsc::channel(64);
    let table = TableState::new();
    let (state_tx, state_rx) = watch::channel(Arc::new(table.clone()));

    tokio::spawn(table_actor_loop(cmd_rx, state_tx, table, config));

    TableHandle {
        command_tx: cmd_tx,
        state_rx,
    }
}

/// The table actor's main loop.
///
/// Processes commands one at a time (no locks needed), then broadcasts
/// the updated state to all sessions via the watch channel.
async fn table_actor_loop(
    mut cmd_rx: mpsc::Receiver<TableCommand>,
    state_tx: watch::Sender<Arc<TableState>>,
    mut table: TableState,
    config: ServerConfig,
) {
    let mut rng = rand::rngs::StdRng::from_os_rng();

    let deal_timer = tokio::time::sleep(Duration::MAX);
    tokio::pin!(deal_timer);
    let mut deal_timer_active = false;

    loop {
        tokio::select! {
            cmd = cmd_rx.recv() => {
                let Some(cmd) = cmd else { break };
                match cmd {
                    TableCommand::Join { name, respond } => {
                        match join_table(&mut table, name, config.starting_chips) {
                            Ok(seat) => {
                                let _ = respond.send(Ok(JoinResult { seat }));
                            }
                            Err(_) => {
                                let _ = respond.send(Err(JoinError::TableFull));
                            }
                        }
                    }
                    TableCommand::Leave { seat } => {
                        leave_table(&mut table, seat, &mut rng);
                    }
                    TableCommand::Action { seat, action } => {
                        if let Err(e) = process_table_action(&mut table, seat, action, &mut rng) {
                            tracing::warn!("action error for seat {}: {}", seat, e);
                        }
                    }
                }
                // Broadcast updated state to all sessions
                let _ = state_tx.send(Arc::new(table.clone()));

                // Start deal animation timer if we just entered Dealing phase
                if table.phase == TablePhase::Dealing && !deal_timer_active {
                    deal_timer
                        .as_mut()
                        .reset(tokio::time::Instant::now() + DEAL_ANIM_DURATION);
                    deal_timer_active = true;
                }
            }
            _ = &mut deal_timer, if deal_timer_active => {
                deal_timer_active = false;
                complete_deal(&mut table);
                let _ = state_tx.send(Arc::new(table.clone()));
            }
        }
    }

    tracing::info!("table actor shutting down");
}
