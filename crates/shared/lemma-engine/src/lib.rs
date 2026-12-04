//! The Lemma engine: model adapters, tools, sessions, providers, the agent loop, and the Connect router over a data
//! directory, served in process for hosts without a network listener.
#![allow(clippy::module_inception)]

pub mod adapter;
pub mod agent;
pub mod db;
pub mod model;
pub mod provider;
pub mod session;
pub mod tool;

mod engine;
mod rpc;

pub use engine::{Engine, EngineOpenError, EngineRequestError, ResponseHead};
