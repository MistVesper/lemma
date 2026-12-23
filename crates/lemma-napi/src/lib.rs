//! Node-API addon that runs the engine inside the Electron utility process and
//! connects clients to it over JSON lines.

mod connection;
mod engine;

pub use connection::Connection;
pub use engine::{Engine, start};
