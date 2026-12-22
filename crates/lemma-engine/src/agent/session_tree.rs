use std::sync::Arc;

use lemma_store::session::Message as StoredMessage;
use uuid::Uuid;

/// Complete message tree snapshot for one session.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionTree {
    /// Active leaf message id of the session, when set.
    pub leaf_id: Option<Uuid>,
    /// Every message in the session tree, ordered oldest first.
    pub messages: Vec<Arc<StoredMessage>>,
}
