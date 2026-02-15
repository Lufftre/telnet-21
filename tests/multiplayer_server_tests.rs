use claude_crew::common::config::ServerConfig;
use claude_crew::game::table::{TableAction, TablePhase};
use claude_crew::server::{spawn_table_actor, TableCommand};
use tokio::sync::oneshot;

#[tokio::test]
async fn test_table_actor_join() {
    let config = ServerConfig::default();
    let handle = spawn_table_actor(config);

    let (tx, rx) = oneshot::channel();
    handle
        .send(TableCommand::Join {
            name: "Alice".into(),
            respond: tx,
        })
        .await
        .unwrap();

    let result = rx.await.unwrap().unwrap();
    assert_eq!(result.seat, 0);

    // Verify state was updated
    let state = handle.current_state();
    assert_eq!(state.player_count(), 1);
    assert_eq!(state.phase, TablePhase::Betting);
}

#[tokio::test]
async fn test_table_actor_join_full_table() {
    let config = ServerConfig::default();
    let handle = spawn_table_actor(config);

    // Fill the table with 5 players
    for i in 0..5 {
        let (tx, rx) = oneshot::channel();
        handle
            .send(TableCommand::Join {
                name: format!("P{}", i),
                respond: tx,
            })
            .await
            .unwrap();
        rx.await.unwrap().unwrap();
    }

    // 6th player should fail
    let (tx, rx) = oneshot::channel();
    handle
        .send(TableCommand::Join {
            name: "Extra".into(),
            respond: tx,
        })
        .await
        .unwrap();

    let result = rx.await.unwrap();
    assert!(result.is_err());
}

#[tokio::test]
async fn test_table_actor_action_updates_state() {
    let config = ServerConfig::default();
    let handle = spawn_table_actor(config);

    // Join
    let (tx, rx) = oneshot::channel();
    handle
        .send(TableCommand::Join {
            name: "Alice".into(),
            respond: tx,
        })
        .await
        .unwrap();
    let join_result = rx.await.unwrap().unwrap();

    // Subscribe to state changes and mark current value as seen
    let mut state_rx = handle.subscribe();
    let _ = state_rx.borrow_and_update();

    // Place bet
    handle
        .send(TableCommand::Action {
            seat: join_result.seat,
            action: TableAction::PlaceBet(100),
        })
        .await
        .unwrap();

    // Wait for state update (after the action)
    state_rx.changed().await.unwrap();
    let state = state_rx.borrow_and_update().clone();

    // After single player bets, cards are dealt. Phase is now Dealing (animation).
    assert!(
        matches!(state.phase, TablePhase::Dealing),
        "expected Dealing after bet, got {:?}",
        state.phase
    );
    let alice = state.seats[0].as_ref().unwrap();
    assert!(alice.chips < 1000, "chips should be less than starting after bet");
    assert_eq!(alice.hands[0].hand.len(), 2);

    // Wait for deal animation timer to complete (~500ms) — phase transitions to
    // PlayerTurn or Resolution (if natural blackjack).
    state_rx.changed().await.unwrap();
    let state = state_rx.borrow_and_update().clone();
    assert!(
        matches!(state.phase, TablePhase::PlayerTurn { .. } | TablePhase::Resolution),
        "expected PlayerTurn or Resolution after deal animation, got {:?}",
        state.phase
    );
}

#[tokio::test]
async fn test_table_actor_leave_updates_state() {
    let config = ServerConfig::default();
    let handle = spawn_table_actor(config);

    // Join
    let (tx, rx) = oneshot::channel();
    handle
        .send(TableCommand::Join {
            name: "Alice".into(),
            respond: tx,
        })
        .await
        .unwrap();
    rx.await.unwrap().unwrap();

    let mut state_rx = handle.subscribe();
    let _ = state_rx.borrow_and_update();

    // Leave
    handle
        .send(TableCommand::Leave { seat: 0 })
        .await
        .unwrap();

    state_rx.changed().await.unwrap();
    let state = state_rx.borrow_and_update().clone();

    assert_eq!(state.player_count(), 0);
    assert_eq!(state.phase, TablePhase::WaitingForPlayers);
}

#[tokio::test]
async fn test_table_actor_concurrent_joins() {
    let config = ServerConfig::default();
    let handle = spawn_table_actor(config);

    // Send multiple joins concurrently
    let mut rxs = Vec::new();
    for i in 0..3 {
        let (tx, rx) = oneshot::channel();
        handle
            .send(TableCommand::Join {
                name: format!("P{}", i),
                respond: tx,
            })
            .await
            .unwrap();
        rxs.push(rx);
    }

    // All should succeed with unique seats
    let mut seats = Vec::new();
    for rx in rxs {
        let result = rx.await.unwrap().unwrap();
        seats.push(result.seat);
    }

    // All seats should be unique
    seats.sort();
    seats.dedup();
    assert_eq!(seats.len(), 3);

    let state = handle.current_state();
    assert_eq!(state.player_count(), 3);
}
