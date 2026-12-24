use std::fmt::Display;

/// Id of the step showing block `block_index` of message `message_id`.
pub(crate) fn step_id(message_id: &str, block_index: impl Display) -> String {
    format!("{message_id}:{block_index}")
}

/// The message id and block index in `step_id`.
pub(crate) fn split_step_id(step_id: &str) -> Option<(&str, usize)> {
    let (message_id, block_index) = step_id.rsplit_once(':')?;
    Some((message_id, block_index.parse().ok()?))
}
