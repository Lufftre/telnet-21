use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use rand::SeedableRng;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Sleep;

use crate::common::config::ServerConfig;
use crate::game::table::{
    complete_deal, complete_dealer_flip, dealer_draw_one, join_table, leave_table,
    process_table_action, resolve_round_mp, HitTarget, SeatId, TableAction, TablePhase, TableState,
};
use crate::tui::card_render::{DEAL_ANIM_DURATION, DEAL_CARD_SLIDE, FLIP_ANIM_DURATION};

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

/// What type of animation completion is pending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AnimPending {
    None,
    /// Deal animation complete (500ms) — call complete_deal().
    CompleteDeal,
    /// Player hit animation complete (120ms) — clear hit_anim.
    ClearHitAnim,
    /// Dealer flip animation complete (250ms) — reveal hole card, start draws.
    DealerFlip,
    /// Dealer hit animation complete (120ms) — clear hit_anim, check for more draws.
    DealerHit,
}

/// Check table state and arm the animation timer if needed.
///
/// Priority: deal > hit > flip. Only schedules if nothing is pending.
fn schedule_anim(
    table: &TableState,
    timer: Pin<&mut Sleep>,
    pending: &mut AnimPending,
) {
    if !matches!(pending, AnimPending::None) {
        return;
    }
    let now = tokio::time::Instant::now();
    if table.deal_started.is_some() {
        timer.reset(now + DEAL_ANIM_DURATION);
        *pending = AnimPending::CompleteDeal;
    } else if let Some(ref hit) = table.hit_anim {
        timer.reset(now + DEAL_CARD_SLIDE);
        *pending = match hit.target {
            HitTarget::Dealer => AnimPending::DealerHit,
            HitTarget::Player(_) => AnimPending::ClearHitAnim,
        };
    } else if table.flip_anim.is_some() {
        timer.reset(now + FLIP_ANIM_DURATION);
        *pending = AnimPending::DealerFlip;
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

    let anim_timer = tokio::time::sleep(Duration::MAX);
    tokio::pin!(anim_timer);
    let mut anim_pending = AnimPending::None;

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
                schedule_anim(&table, anim_timer.as_mut(), &mut anim_pending);
            }
            _ = &mut anim_timer, if !matches!(anim_pending, AnimPending::None) => {
                match std::mem::replace(&mut anim_pending, AnimPending::None) {
                    AnimPending::CompleteDeal => {
                        complete_deal(&mut table);
                    }
                    AnimPending::ClearHitAnim => {
                        table.hit_anim = None;
                    }
                    AnimPending::DealerFlip => {
                        if table.phase == TablePhase::DealerTurn {
                            complete_dealer_flip(&mut table);
                            if !dealer_draw_one(&mut table) {
                                resolve_round_mp(&mut table);
                            }
                        }
                    }
                    AnimPending::DealerHit => {
                        if table.phase == TablePhase::DealerTurn {
                            table.hit_anim = None;
                            if !dealer_draw_one(&mut table) {
                                resolve_round_mp(&mut table);
                            }
                        }
                    }
                    AnimPending::None => unreachable!(),
                }
                let _ = state_tx.send(Arc::new(table.clone()));
                schedule_anim(&table, anim_timer.as_mut(), &mut anim_pending);
            }
        }
    }

    tracing::info!("table actor shutting down");
}
