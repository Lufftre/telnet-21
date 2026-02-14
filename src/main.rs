use claude_crew::common::config::ServerConfig;
use claude_crew::server::Server;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize structured logging
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config = ServerConfig::default();
    tracing::info!(
        "starting blackjack server on {} (max {} connections)",
        config.bind_addr,
        config.max_connections
    );

    // Shutdown channel — set to true on SIGINT/SIGTERM
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    // Spawn signal handler
    tokio::spawn(async move {
        let _ = tokio::signal::ctrl_c().await;
        tracing::info!("received ctrl-c, initiating shutdown");
        let _ = shutdown_tx.send(true);
    });

    let server = Server::new(config);
    server.run(shutdown_rx).await?;

    Ok(())
}
