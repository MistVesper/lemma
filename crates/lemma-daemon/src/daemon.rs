use std::error::Error;
use std::io;
use std::process;

use lemma_engine::{CatalogRefresh, Engine};
use tokio::net::TcpListener;
use tokio::signal;

use crate::config::Config;

const SIGINT_EXIT_CODE: i32 = 130;

#[expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "daemon lifecycle status on stdio"
)]
pub(crate) async fn run() -> Result<(), Box<dyn Error>> {
    let config = Config::from_env()?;
    let engine = Engine::open(&config.data_dir, CatalogRefresh::Background)
        .await
        .inspect_err(|e| tracing::error!(error = %e, "engine startup failed"))?;
    let listener = TcpListener::bind(("127.0.0.1", config.port)).await?;
    println!("listening on {}", listener.local_addr()?);
    let stop_engine = engine.shutdown_fn();
    let shutdown = async move {
        match shutdown_signal().await {
            Ok(()) => println!("shutting down"),
            Err(e) => eprintln!("shutdown signal error: {e}"),
        }
        stop_engine();
        tokio::spawn(async {
            if shutdown_signal().await.is_ok() {
                eprintln!("second interrupt received, exiting immediately");
                process::exit(SIGINT_EXIT_CODE);
            }
        });
    };
    lemma_daemon::serve(listener, engine.clone(), shutdown).await?;
    engine.close().await;
    Ok(())
}

#[cfg(unix)]
async fn shutdown_signal() -> io::Result<()> {
    use tokio::signal::unix::{self, SignalKind};

    let mut terminate = unix::signal(SignalKind::terminate())?;
    tokio::select! {
        result = signal::ctrl_c() => result,
        _ = terminate.recv() => Ok(()),
    }
}

#[cfg(not(unix))]
async fn shutdown_signal() -> io::Result<()> {
    signal::ctrl_c().await
}
