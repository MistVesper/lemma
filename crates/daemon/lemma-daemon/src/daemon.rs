use std::env;
use std::error::Error;
use std::io;
use std::path::PathBuf;

use lemma_engine::Engine;
use tokio::net::TcpListener;
use tokio::signal;

pub(crate) async fn run() -> Result<(), Box<dyn Error>> {
    let data_dir = match env::var("LEMMA_DATA_DIR") {
        Ok(raw) => PathBuf::from(raw),
        Err(env::VarError::NotPresent) => PathBuf::from("./data"),
        Err(e) => return Err(e.into()),
    };
    let port: u16 = match env::var("LEMMA_PORT") {
        Ok(raw) => raw.parse()?,
        Err(env::VarError::NotPresent) => 1025,
        Err(e) => return Err(e.into()),
    };
    let engine = Engine::open(&data_dir).await?;
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    println!("listening on {}", listener.local_addr()?);
    lemma_daemon::serve(listener, engine.router(), async {
        match shutdown_signal().await {
            Ok(()) => println!("shutting down"),
            Err(e) => eprintln!("shutdown signal error: {e}"),
        }
    })
    .await?;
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
