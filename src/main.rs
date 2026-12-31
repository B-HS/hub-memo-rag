use std::{env, error::Error, process::ExitCode};

use hub_memo_rag::{Config, Worker};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "cannot start");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    let config = Config::read(|name| env::var(name).ok())?;
    tracing::info!(hub = %config.hub_url, embeddings = %config.embeddings_url, model = config.model, "starting");
    let worker = Worker::new(&config)?;
    tokio::select! {
        () = worker.run() => {}
        () = stopped() => tracing::info!("stopping"),
    }
    Ok(())
}

/// Waits until somebody or the system wants this server to end.
async fn stopped() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let Ok(mut terminated) = signal(SignalKind::terminate()) else {
            return;
        };
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = terminated.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}
