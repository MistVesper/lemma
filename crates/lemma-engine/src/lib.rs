//! Runtime engine: agent turn execution, ConnectRPC router, loopback HTTP server, and data-directory assembly.

pub mod agent;
mod app_error;
mod engine;
mod engine_open_error;
pub mod logging;
mod loopback_host;
mod loopback_server;
mod rpc;
mod secrets;

pub use app_error::app_error;
pub use engine::Engine;
pub use engine_open_error::EngineOpenError;
pub use loopback_host::require_loopback_host;
pub use loopback_server::LoopbackServer;
