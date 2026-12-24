use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

const MAX_ID_LEN: usize = 64;

/// Tool call ids of one request in the form Anthropic accepts (`^[a-zA-Z0-9_-]{1,64}$`).
///
/// Ids are assigned in message order, so a longer history keeps the ids of its prefix and
/// with them the cached prompt.
#[derive(Default)]
pub(super) struct ToolUseIds<'msg> {
    assigned: HashMap<&'msg str, Cow<'msg, str>>,
    taken: HashSet<Cow<'msg, str>>,
}

impl<'msg> ToolUseIds<'msg> {
    /// The id sent for `id`: the same one for a call and its result, and a different one for
    /// every other `id`.
    pub(super) fn wire_id(&mut self, id: &'msg str) -> Cow<'msg, str> {
        if let Some(wire_id) = self.assigned.get(id) {
            return wire_id.clone();
        }
        let base = sanitized(id);
        let mut wire_id = base.clone();
        let mut occurrence = 1_u32;
        while self.taken.contains(&wire_id) {
            occurrence += 1;
            let suffix = format!("_{occurrence}");
            let kept = base.len().min(MAX_ID_LEN - suffix.len());
            wire_id = Cow::Owned(format!("{}{suffix}", &base[..kept]));
        }
        self.taken.insert(wire_id.clone());
        self.assigned.insert(id, wire_id.clone());
        wire_id
    }
}

fn sanitized(id: &str) -> Cow<'_, str> {
    let is_valid = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
    if id.is_empty() {
        return Cow::Borrowed("_");
    }
    if id.len() <= MAX_ID_LEN && id.chars().all(is_valid) {
        return Cow::Borrowed(id);
    }
    let replaced = id
        .chars()
        .take(MAX_ID_LEN)
        .map(|c| if is_valid(c) { c } else { '_' });
    Cow::Owned(replaced.collect())
}
