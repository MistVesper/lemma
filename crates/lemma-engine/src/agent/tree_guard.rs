use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::fs::File;
use tokio::sync::MutexGuard;

use crate::agent::loaded_tree::LoadedTree;

/// One session's tree lock contents: the resident tree and its open log handle.
#[derive(Debug, Default)]
pub(crate) struct HandleTreeState {
    pub(crate) deleted: bool,
    pub(crate) tree: Option<LoadedTree>,
    pub(crate) log: Option<File>,
}

/// Exclusive access to one session's tree state that, on release, mirrors the resident
/// tree's approximate size so budget accounting reads it without taking the lock.
pub(crate) struct TreeGuard<'handle> {
    state: MutexGuard<'handle, HandleTreeState>,
    resident_bytes: &'handle AtomicUsize,
}

impl<'handle> TreeGuard<'handle> {
    pub(crate) fn new(
        state: MutexGuard<'handle, HandleTreeState>,
        resident_bytes: &'handle AtomicUsize,
    ) -> Self {
        Self {
            state,
            resident_bytes,
        }
    }
}

impl Deref for TreeGuard<'_> {
    type Target = HandleTreeState;

    fn deref(&self) -> &HandleTreeState {
        &self.state
    }
}

impl DerefMut for TreeGuard<'_> {
    fn deref_mut(&mut self) -> &mut HandleTreeState {
        &mut self.state
    }
}

impl Drop for TreeGuard<'_> {
    fn drop(&mut self) {
        let bytes = self.state.tree.as_ref().map_or(0, |tree| tree.approx_bytes);
        self.resident_bytes.store(bytes, Ordering::Relaxed);
    }
}
