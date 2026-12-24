/// A pending rewind: the next message goes under `parent_id`.
#[derive(Debug)]
pub(crate) struct Rewind {
    /// Active leaf before the first rewind.
    pub(crate) leaf_id: Option<String>,
    /// Parent of the question the next message replaces; `None` for a root question.
    pub(crate) parent_id: Option<String>,
    /// Composer text before the first rewind.
    pub(crate) draft: String,
}
