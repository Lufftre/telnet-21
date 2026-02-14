use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::common::config::ServerConfig;
use crate::common::error::AppError;
use crate::server::session::Session;

/// The TCP server that accepts connections and spawns sessions.
pub struct Server {
    config: ServerConfig,
}

impl Server {
    pub fn new(config: ServerConfig) -> Self {
        Self { config }
    }

    /// Start accepting connections. Runs until the shutdown signal is received.
    pub async fn run(
        &self,
        mut shutdown: watch::Receiver<bool>,
    ) -> Result<(), AppError> {
        let listener = TcpListener::bind(self.config.bind_addr).await?;
        tracing::info!("listening on {}", self.config.bind_addr);

        let active_connections = Arc::new(AtomicUsize::new(0));

        loop {
            tokio::select! {
                result = listener.accept() => {
                    let (stream, addr) = result?;
                    let count = active_connections.load(Ordering::Relaxed);

                    if count >= self.config.max_connections {
                        tracing::warn!(
                            "rejecting connection from {}: max connections ({}) reached",
                            addr,
                            self.config.max_connections
                        );
                        drop(stream);
                        continue;
                    }

                    active_connections.fetch_add(1, Ordering::Relaxed);
                    tracing::info!("new connection from {} (active: {})", addr, count + 1);

                    let config = self.config.clone();
                    let connections = Arc::clone(&active_connections);

                    tokio::spawn(async move {
                        match Session::new(stream, config).await {
                            Ok(mut session) => {
                                if let Err(e) = session.run().await {
                                    tracing::error!("session error for {}: {}", addr, e);
                                }
                            }
                            Err(e) => {
                                tracing::error!("failed to create session for {}: {}", addr, e);
                            }
                        }
                        let remaining = connections.fetch_sub(1, Ordering::Relaxed) - 1;
                        tracing::info!("connection from {} closed (active: {})", addr, remaining);
                    });
                }
                _ = shutdown.changed() => {
                    if *shutdown.borrow() {
                        tracing::info!("shutdown signal received, stopping listener");
                        break;
                    }
                }
            }
        }

        Ok(())
    }
}
