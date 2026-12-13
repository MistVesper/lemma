//! Session domain: lifecycle (create, rename, delete), append-only `.jsonl`
//! message tree persistence with tail-truncating crash recovery, and the
//! rebuildable `session_index` SQLite table.

mod item;
mod message;
mod session_entry;
mod session_error;
mod session_log_io;
mod session_service;
mod tree;

pub use item::Session;
pub use message::{Message, MessageStatus};
pub use session_entry::{ParsedSessionLog, SessionEntry};
pub use session_error::SessionError;
pub use session_log_io::{append_entry_to_file, open_append_log, read_parsed_log};
pub use session_service::{BranchTarget, SessionService, SessionTree};
pub use tree::{
    UnclosedTurnAction, build_context_path, is_valid_turn_boundary, unclosed_turn_actions,
};
