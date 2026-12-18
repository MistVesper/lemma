//! The Lemma daemon binary: serves the Connect router from `lemma-engine`
//! and the embedded web build.

use std::error::Error;

use lemma_engine::logging::{Console, install};

mod config;
mod daemon;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    dotenvy::dotenv().ok();
    install(Console::Stderr);
    daemon::run().await
}
