//! Local persistence primitives: JSON files that are replaced atomically and the exclusive lock
//! on a data directory.

mod data_dir_lock;
mod data_dir_lock_error;
mod json_file;

pub use data_dir_lock::DataDirLock;
pub use data_dir_lock_error::DataDirLockError;
pub use json_file::{JsonFile, write_json};
