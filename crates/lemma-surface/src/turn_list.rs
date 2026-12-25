use std::collections::HashMap;

use lemma_core::wire::{Message, MessageRole};

use crate::block_text;
use crate::message_tree::MessageTree;
use crate::question::Question;
use crate::surface_output::TurnUpdate;
use crate::transcript::Transcript;
use crate::turn_projection::TurnSource;
use crate::turn_steps::SettledCalls;
use crate::turn_view::TurnView;

/// The turns the client shows, from which every change of the turn list is derived.
#[derive(Debug, Default)]
pub(crate) struct TurnList {
    shown: Vec<ShownTurn>,
    /// Keys of turns shown before the engine assigned their question id, by that id.
    keys: HashMap<String, String>,
    calls: SettledCalls,
}

#[derive(Debug)]
struct ShownTurn {
    /// Tree positions of a closed turn, whose view stays the same while they do; empty for a
    /// turn that can still change.
    settled: Vec<usize>,
    view: TurnView,
    /// Whether reply text follows the latest step.
    ends_with_text: bool,
}

impl TurnList {
    pub(crate) fn last(&self) -> Option<&TurnView> {
        self.shown.last().map(|turn| &turn.view)
    }

    /// Whether reply text follows the latest step of the last turn.
    pub(crate) fn last_ends_with_text(&self) -> bool {
        self.shown.last().is_some_and(|turn| turn.ends_with_text)
    }

    /// Keeps `key` for the turn whose question got the id `question_id`.
    pub(crate) fn keep_key(&mut self, question_id: String, key: String) {
        self.keys.insert(question_id, key);
    }

    /// Forgets every tree position; replacing the messages of the tree invalidates them.
    pub(crate) fn forget_positions(&mut self) {
        self.calls.clear();
        for turn in &mut self.shown {
            turn.settled.clear();
        }
    }

    /// Shows `transcript`, whose last turn is `open`; `None` when no turn looks different.
    pub(crate) fn update(&mut self, transcript: &Transcript, open: bool) -> Option<TurnUpdate> {
        let Transcript {
            tree,
            tail,
            failure,
        } = transcript;
        let shown_before = self.shown.len();
        let settled = settled_turns(tree);
        let count = settled.len() + usize::from(tail.question.is_some());
        let mut keep = count.min(shown_before);
        let last = TurnSource {
            tree,
            answers: &[],
            tail: Some(tail),
            open,
            failure: failure.as_ref(),
        };
        let last_can_change = open || !tail.is_empty() || failure.is_some();
        for (index, &turn) in settled.iter().enumerate() {
            let can_change = last_can_change && index + 1 == count;
            if !can_change
                && self
                    .shown
                    .get(index)
                    .is_some_and(|shown| shown.settled == turn)
            {
                continue;
            }
            let answers = &turn[1..];
            let source = if can_change {
                TurnSource { answers, ..last }
            } else {
                TurnSource::closed(tree, answers)
            };
            let question = self.settled_question(tree.message(turn[0]));
            let shown = ShownTurn {
                settled: if can_change {
                    Vec::new()
                } else {
                    turn.to_vec()
                },
                view: source.view(question, &mut self.calls),
                ends_with_text: source.ends_with_text(),
            };
            if self.place(index, shown) {
                keep = keep.min(index);
            }
        }
        if let Some(question) = &tail.question {
            let shown = ShownTurn {
                settled: Vec::new(),
                view: last.view(question.clone(), &mut self.calls),
                ends_with_text: last.ends_with_text(),
            };
            if self.place(settled.len(), shown) {
                keep = keep.min(settled.len());
            }
        }
        self.shown.truncate(count);
        if keep == count && count == shown_before {
            return None;
        }
        let changed = self.shown[keep..].iter();
        Some(TurnUpdate {
            keep: i32::try_from(keep).unwrap_or(i32::MAX),
            tail: changed.map(|turn| turn.view.clone()).collect(),
        })
    }

    /// Puts `turn` at `index`; `true` when another view was there.
    fn place(&mut self, index: usize, turn: ShownTurn) -> bool {
        let Some(shown) = self.shown.get_mut(index) else {
            self.shown.push(turn);
            return false;
        };
        let differs = shown.view != turn.view;
        *shown = turn;
        differs
    }

    fn settled_question(&self, message: &Message) -> Question {
        Question {
            key: self.keys.get(&message.id).unwrap_or(&message.id).clone(),
            id: Some(message.id.clone()),
            text: block_text::message_text(&message.blocks),
            asked_at: message.created_at,
        }
    }
}

/// Positions of the turns on the active path, each starting with its question. Messages before
/// the first question belong to no turn.
fn settled_turns(tree: &MessageTree) -> Vec<&[usize]> {
    let is_question = |position: &usize| tree.message(*position).role == MessageRole::User;
    let path = tree.path();
    let first = path.iter().position(is_question).unwrap_or(path.len());
    path[first..]
        .chunk_by(|_, next| !is_question(next))
        .collect()
}
