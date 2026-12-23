/// A question and the identity of its turn.
#[derive(Debug, Clone)]
pub(crate) struct Question {
    /// Identity of the turn in the turn list.
    pub(crate) key: String,
    /// User message id; `None` until the engine accepts the question.
    pub(crate) id: Option<String>,
    pub(crate) text: String,
    pub(crate) asked_at: i64,
}

impl Question {
    /// The question the engine stored as message `id`.
    pub(crate) fn accepted(id: String, text: String, asked_at: i64) -> Self {
        Self {
            key: id.clone(),
            id: Some(id),
            text,
            asked_at,
        }
    }
}
