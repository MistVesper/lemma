//! Session domain: session creation and deletion, append-only `.jsonl` log
//! records with tail-truncating crash recovery, the in-memory session list
//! built from the logs at startup, and unsent drafts. The engine is the single
//! writer of a session's log and owns its tree rules.

mod item;
mod message;
mod session_entry;
mod session_error;
mod session_log_io;
mod session_service;

pub use item::Session;
pub use message::{Message, MessageStatus};
pub use session_entry::{ParsedSessionLog, SessionEntry};
pub use session_error::SessionError;
pub use session_log_io::{append_entries_to_file, open_append_log, read_parsed_log};
pub use session_service::SessionService;
