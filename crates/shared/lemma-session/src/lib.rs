//! Session domain: lifecycle (create, rename, delete), append-only `.jsonl`
//! message tree persistence, content-addressed binary blobs, and the
//! rebuildable `session_index` SQLite table.
//!
//! # Session invariants
//!
//! - **Append-only `.jsonl` logs and rebuildable index:** each session's
//!   canonical history lives in `<data_dir>/sessions/<id>.jsonl` while
//!   [`SessionService`] maintains `session_index` in SQLite for fast listing
//!   and active-leaf lookups (`rebuild_index` reconstructs `session_index`
//!   from disk). Branching appends under [`BranchTarget::Root`] or a settled
//!   non-user turn boundary without `ToolResult` children
//!   ([`is_valid_turn_boundary`]), never rewriting existing nodes.
//! - **Interrupted writes:** bytes after a log's last newline belong to an
//!   append that did not complete; reads ignore them, the next append
//!   truncates them, and [`SessionService::rebuild_index`] deletes a log
//!   without one complete line, whose create did not complete.
//! - **Context path and format resolution:** [`build_context_path`] walks
//!   `parent_id` from leaf to root so sibling branches never enter model
//!   context; [`SessionService::resolve_branch_parent`] validates the branch
//!   target and extracts the nearest ancestor assistant's `ApiFormat`.

mod blob_store;
mod message;
mod session;
mod session_entry;
mod session_error;
mod session_service;
mod tree;

pub use blob_store::BlobStore;
pub use message::{Message, MessageBody, MessageStatus};
pub use session::Session;
pub use session_error::SessionError;
pub use session_service::{BranchTarget, SessionService, SessionTree};
pub use tree::{build_context_path, is_valid_turn_boundary};
