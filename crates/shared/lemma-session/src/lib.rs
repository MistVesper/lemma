//! Session domain: lifecycle (create, rename, delete), message tree
//! loading, and turn persistence over the `sessions` and `messages`
//! tables. Contains the in-memory message tree projection, branching
//! navigation, and context assembly.
//!
//! # Session invariants
//!
//! - **Append-only message trees:** [`SessionService`] owns all SQL over
//!   `sessions` and `messages`. Branching appends under [`BranchTarget::Root`]
//!   or a settled non-user turn boundary without `ToolResult` children
//!   ([`is_valid_turn_boundary`]), never rewriting existing nodes.
//! - **Context path and format resolution:** [`build_context_path`] walks
//!   `parent_id` from leaf to root so sibling branches never enter model
//!   context; [`SessionService::resolve_branch_parent`] validates the branch
//!   target and extracts the nearest ancestor assistant's `ApiFormat`.

mod message;
mod session;
mod session_error;
mod session_service;
mod tree;

pub use message::{Message, MessageBody, MessageStatus};
pub use session::{LastModel, Session};
pub use session_error::SessionError;
pub use session_service::{BranchTarget, MessageUpdate, SessionService, SessionTree};
pub use tree::{build_context_path, is_valid_turn_boundary};
