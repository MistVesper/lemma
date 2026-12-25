use uuid::Uuid;

/// Target parent selection when starting or branching a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchTarget {
    /// Continues from the session's current `leaf_id`.
    ActiveLeaf,
    /// Starts a new root branch (`parent_id = None`).
    Root,
    /// Appends under the given message id.
    Message(Uuid),
}
