//! Sessions: append-only `.jsonl` logs with tail-truncating crash recovery, the in-memory session
//! list built from them at startup, unsent drafts, and the rules of a session's message tree. The
//! engine is the single writer of a session's log.

mod branch_target;
mod loaded_tree;
mod message;
mod session;
mod session_entry;
mod session_error;
mod session_log_writer;
mod session_service;
mod session_title;
mod session_tree;

pub use branch_target::BranchTarget;
pub use loaded_tree::LoadedTree;
pub use message::{ContextUpdate, Message, MessageStatus};
pub use session::Session;
pub use session_entry::SessionEntry;
pub use session_error::SessionError;
pub use session_log_writer::SessionLogWriter;
pub use session_service::SessionService;
pub use session_title::initial_title;
pub use session_tree::SessionTree;
