use std::sync::Arc;

use uuid::Uuid;

use crate::message::Message as StoredMessage;

/// Complete message tree snapshot for one session.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionTree {
    /// Active leaf message id of the session, when set.
    pub leaf_id: Option<Uuid>,
    /// Every message in the session tree, ordered oldest first.
    pub messages: Vec<Arc<StoredMessage>>,
}
