//! The Lemma engine: model adapters, tools, sessions, providers, the agent
//! loop, and the Connect router over a data directory, served in-process for
//! hosts without a network listener.
#![allow(clippy::module_inception)]

pub mod adapter;
pub mod agent;
pub mod db;
pub mod model;
pub mod provider;
pub mod rpc;
pub mod session;
pub mod tool;

mod engine;
mod engine_open_error;
mod in_process_engine;
mod in_process_transport;
mod in_process_transport_error;
mod secrets;

pub use engine::Engine;
pub use engine_open_error::EngineOpenError;
pub use in_process_engine::InProcessEngine;
pub use in_process_transport::{InProcessTransport, ResponseHead};
pub use in_process_transport_error::InProcessTransportError;
