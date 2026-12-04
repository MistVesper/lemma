//! Sessions and their message trees in the `sessions` and `messages` tables. A turn continues from a
//! parent message; the path from the root to a leaf is the turn's context.

mod session;
mod session_service;
mod tree;

pub use session::{BranchTarget, LastModel, Message, MessageStatus, MessageUpdate, Session, SessionError, SessionTree};
pub use session_service::SessionService;
pub use tree::build_context_path;
