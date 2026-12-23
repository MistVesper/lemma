//! The Lemma daemon's HTTP application: the engine's JSON line connections
//! over the `/rpc` WebSocket, with the embedded web build as fallback, served
//! only to requests addressed to a loopback host.

mod http_server;
mod loopback_host;
mod rpc;
mod same_origin;
mod web;
mod web_dist;

pub use http_server::{app, serve};
