//! Runtime engine: agent turn execution, ConnectRPC router, and data-directory assembly.

pub mod agent;
mod engine;
mod engine_open_error;
mod in_process_engine;
mod in_process_transport;
mod in_process_transport_error;
mod rpc;
mod secrets;

pub use engine::Engine;
pub use engine_open_error::EngineOpenError;
pub use in_process_engine::InProcessEngine;
pub use in_process_transport::{InProcessTransport, ResponseHead};
pub use in_process_transport_error::InProcessTransportError;
