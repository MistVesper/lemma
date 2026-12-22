//! Runtime engine: agent turn execution, wire request handling and its JSON line connections, ConnectRPC router, loopback HTTP server, and data-directory assembly.

pub mod agent;
mod client_connection;
mod data_dir_lock;
mod engine;
mod engine_open_error;
mod failure_log;
mod frame_multiplexer;
pub mod logging;
mod loopback_host;
mod loopback_server;
mod projection;
mod request;
mod rpc;
mod watch;

pub use client_connection::ClientConnection;
pub use engine::Engine;
pub use engine_open_error::EngineOpenError;
pub use loopback_host::require_loopback_host;
pub use loopback_server::LoopbackServer;
pub use watch::Watch;
