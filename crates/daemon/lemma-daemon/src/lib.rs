//! The Lemma daemon's HTTP application: an API router with the embedded
//! web build as fallback, served only to requests addressed to a loopback
//! host.

mod http_server;
mod loopback_host;
mod web;
mod web_dist;

pub use http_server::{app, serve};
