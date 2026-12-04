//! ConnectRPC bindings generated from `proto/`, plus the coded business errors. New `.proto` files must also be
//! registered in this crate's `build.rs`, whose file list is explicit.

/// Generated message and service types, rooted at `lemma::v1`.
pub mod proto {
    #![allow(missing_debug_implementations, missing_docs, clippy::nursery, clippy::pedantic, clippy::restriction)]

    connectrpc::include_generated!();
}

pub mod error;

pub use error::app_error;
pub use proto::lemma;
