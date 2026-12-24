//! Session domain: session creation and deletion, append-only `.jsonl` log
//! records with tail-truncating crash recovery, the in-memory session list
//! built from the logs at startup, unsent drafts, and the named workspaces that
//! sessions can be bound to. The engine is the single writer of a session's log and
//! owns its tree rules.

mod item;
mod message;
mod session_entry;
mod session_error;
mod session_log_writer;
mod session_service;
mod workspace_name;

pub use item::Session;
pub use message::{ContextUpdate, Message, MessageStatus};
pub use session_entry::SessionEntry;
pub use session_error::SessionError;
pub use session_log_writer::SessionLogWriter;
pub use session_service::SessionService;
