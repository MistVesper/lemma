//! Message types generated from `proto/` with buffa: owned messages, borrowed
//! views, and proto3 JSON. `lemma-engine` generates the Connect service stubs
//! over these types from the descriptor set this crate's build script
//! publishes, so depending on this crate pulls in no RPC runtime.
//!
//! New `.proto` files must also be registered in this crate's `build.rs`;
//! the file list there is explicit and nothing scans the directory.

/// Generated message types, rooted at `lemma::v1`.
pub mod proto {
    #![allow(
        missing_debug_implementations,
        missing_docs,
        clippy::nursery,
        clippy::pedantic,
        clippy::restriction
    )]

    include!(concat!(env!("OUT_DIR"), "/_buffa.rs"));
}

pub use proto::lemma;
