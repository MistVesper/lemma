use lemma_core::wire::{Message, MessageRole, MessageStatus};

use crate::block_text;
use crate::message_tree::MessageTree;
use crate::tree_row::{TreeRail, TreeRow, TreeRowKind, TreeTitle};
use crate::turn_projection;

/// The rows of `tree` from the roots down, the active path first at every fork.
pub(crate) fn tree_rows(tree: &MessageTree) -> Vec<TreeRow> {
    let forest = Forest::of(tree);
    let mut rows = Vec::new();
    let mut pending = Vec::new();
    push_siblings(&mut pending, forest.ordered(&forest.roots), &[], false);
    while let Some(next) = pending.pop() {
        let chain = forest.chain(next.first);
        let children = forest.ordered(&forest.children[chain[chain.len() - 1]]);
        rows.push(forest.row(&chain, next.rails, next.has_top_spine, children.is_empty()));
        push_siblings(&mut pending, children, &next.rails_below, true);
    }
    rows
}

/// A row to emit.
struct PendingRow {
    /// Position of the first message the row stands for.
    first: usize,
    rails: Vec<TreeRail>,
    /// Rails of the rows under it.
    rails_below: Vec<TreeRail>,
    has_top_spine: bool,
}

/// Stacks `siblings` so that the first is popped first. An only child continues the line of its
/// parent; several fork off one rail further right.
fn push_siblings(
    pending: &mut Vec<PendingRow>,
    siblings: Vec<usize>,
    rails: &[TreeRail],
    has_parent: bool,
) {
    if let [only] = siblings[..] {
        pending.push(PendingRow {
            first: only,
            rails: rails.to_vec(),
            rails_below: rails.to_vec(),
            has_top_spine: has_parent,
        });
        return;
    }
    let with = |rail: TreeRail| [rails, &[rail]].concat();
    for (index, first) in siblings.into_iter().rev().enumerate() {
        let is_last = index == 0;
        pending.push(PendingRow {
            first,
            rails: with(TreeRail::Tee),
            rails_below: with(if is_last {
                TreeRail::Empty
            } else {
                TreeRail::Bar
            }),
            has_top_spine: false,
        });
    }
}

struct Forest<'tree> {
    tree: &'tree MessageTree,
    roots: Vec<usize>,
    /// Children of each message in arrival order.
    children: Vec<Vec<usize>>,
    on_path: Vec<bool>,
}

impl<'tree> Forest<'tree> {
    fn of(tree: &'tree MessageTree) -> Self {
        let mut roots = Vec::new();
        let mut children = vec![Vec::new(); tree.len()];
        for position in 0..tree.len() {
            match tree.parent(position) {
                Some(parent) => children[parent].push(position),
                None => roots.push(position),
            }
        }
        let mut on_path = vec![false; tree.len()];
        for &position in tree.path() {
            on_path[position] = true;
        }
        Self {
            tree,
            roots,
            children,
            on_path,
        }
    }

    fn ordered(&self, siblings: &[usize]) -> Vec<usize> {
        let mut ordered = siblings.to_vec();
        ordered.sort_by_key(|&position| !self.on_path[position]);
        ordered
    }

    /// The messages one row stands for: a question alone, or a reply or tool result with the
    /// replies and tool results that follow it as only children.
    fn chain(&self, first: usize) -> Vec<usize> {
        let mut chain = vec![first];
        if self.is_question(first) {
            return chain;
        }
        let mut tail = first;
        while let [only] = self.children[tail][..]
            && !self.is_question(only)
        {
            chain.push(only);
            tail = only;
        }
        chain
    }

    fn row(
        &self,
        chain: &[usize],
        rails: Vec<TreeRail>,
        has_top_spine: bool,
        is_leaf: bool,
    ) -> TreeRow {
        let messages: Vec<&Message> = chain
            .iter()
            .map(|&position| self.tree.message(position))
            .collect();
        let last = messages[messages.len() - 1];
        let mut replies = messages
            .iter()
            .rev()
            .filter(|message| message.role == MessageRole::Assistant);
        let speaker = replies.next().copied().unwrap_or(last);
        let label = messages.iter().rev().find_map(|message| {
            let label = message.label.as_ref()?;
            (!label.trim().is_empty()).then(|| label.clone())
        });
        let (kind, title) = if last.role == MessageRole::User {
            let text = block_text::message_text(&last.blocks);
            (TreeRowKind::Question, TreeTitle::Text(text))
        } else {
            (TreeRowKind::Answer, answer_title(&messages, speaker))
        };
        TreeRow {
            id: last.id.clone(),
            kind,
            title,
            label,
            model: speaker.model.clone(),
            created_at: speaker.created_at,
            rails,
            has_top_spine,
            on_path: chain.iter().any(|&position| self.on_path[position]),
            is_leaf,
        }
    }

    fn is_question(&self, position: usize) -> bool {
        self.tree.message(position).role == MessageRole::User
    }
}

/// The latest reply text of `chain`, else why its last reply failed, else the model.
fn answer_title(chain: &[&Message], last_reply: &Message) -> TreeTitle {
    let text = chain
        .iter()
        .rev()
        .filter(|message| message.role == MessageRole::Assistant)
        .map(|message| block_text::message_text(&message.blocks))
        .find(|text| !text.is_empty());
    match text {
        Some(text) => TreeTitle::Text(text),
        None if last_reply.status == MessageStatus::Error => {
            TreeTitle::Failed(turn_projection::message_failure(last_reply))
        }
        None => TreeTitle::Text(last_reply.model.clone().unwrap_or_default()),
    }
}
