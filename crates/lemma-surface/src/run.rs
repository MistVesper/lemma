#![deny(clippy::wildcard_enum_match_arm)]

use lemma_core::wire::{SessionEvent, SessionEventKind};

use crate::outbox::Outbox;
use crate::question::Question;
use crate::reconnect_delay::reconnect_delay_ms;
use crate::touched::Touched;
use crate::transcript::Transcript;

/// A watched run of the session: one turn, and the turns queued behind it.
#[derive(Debug)]
pub(crate) struct Run {
    pub(crate) link: Link,
    /// Broken watches since the last frame.
    pub(crate) failures: i32,
    /// Whether the end of the current turn has not arrived.
    pub(crate) turn_open: bool,
    pub(crate) queued_count: usize,
    /// Question whose turn the engine started when this run had already ended there.
    pub(crate) successor: Option<Question>,
}

/// What a [`Run`] waits for.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Link {
    /// Frames of watch `ticket`, which has delivered the events up to `cursor`.
    Watching { ticket: i32, cursor: Cursor },
    /// Delay `ticket`, after which the watch resumes; without a position to resume from, the
    /// messages are loaded again first.
    Retrying { ticket: i32, resume: Option<Cursor> },
    /// The messages of the session.
    Reloading,
}

/// Position in the events of a run; the default one is before the first event.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Cursor {
    pub(crate) after_seq: i64,
    pub(crate) epoch: i64,
}

impl Run {
    /// A run whose open turn is watched from its first event through `link`.
    pub(crate) fn new(link: Link) -> Self {
        Self {
            link,
            failures: 0,
            turn_open: true,
            queued_count: 0,
            successor: None,
        }
    }

    /// Follows the run through `link` again from its first event, with its messages loaded again.
    /// The failures stay, because loading messages does not prove that the watch works.
    pub(crate) fn restart(&mut self, link: Link) {
        self.link = link;
        self.turn_open = true;
        self.queued_count = 0;
    }

    /// Waits longer after each failure before the next attempt, which resumes from `resume`.
    pub(crate) fn retry(&mut self, resume: Option<Cursor>, outbox: &mut Outbox) {
        self.failures = self.failures.saturating_add(1);
        self.link = outbox.retry_after(reconnect_delay_ms(self.failures), resume);
    }

    /// The position a watch of the run resumes from; `None` while the messages have to be loaded
    /// again first.
    pub(crate) fn resume(&self) -> Option<Cursor> {
        match self.link {
            Link::Watching { cursor, .. } => Some(cursor),
            Link::Retrying { resume, .. } => resume,
            Link::Reloading => None,
        }
    }

    /// Whether the last turn ended and none waits; a queued turn starts in the frame that ends
    /// the one before it.
    pub(crate) fn has_ended(&self) -> bool {
        !self.turn_open && self.queued_count == 0
    }

    pub(crate) fn apply(&mut self, event: SessionEvent, transcript: &mut Transcript) -> Touched {
        let at = event.occurred_at;
        match event.kind {
            SessionEventKind::TurnStarted(turn) => {
                self.turn_open = true;
                transcript.start_turn(turn, at);
            }
            SessionEventKind::StepStarted(step) => transcript.start_step(step, at),
            SessionEventKind::TextDelta(delta) => return transcript.append_text(delta, at),
            SessionEventKind::ThinkingDelta(delta) => return transcript.append_thinking(delta, at),
            SessionEventKind::ToolCallStarted(call) => transcript.start_tool(call),
            SessionEventKind::ToolCallUpdated(update) => return transcript.append_output(&update),
            SessionEventKind::WebSearchStarted(search) => {
                return transcript.start_search(search, at);
            }
            SessionEventKind::WebSearchFinished(search) => {
                return transcript.finish_search(search, at);
            }
            SessionEventKind::MessageSettled(message) => transcript.settle(*message),
            SessionEventKind::QueueUpdated(queue) => {
                self.queued_count = queue.len();
                return Touched::NOTHING;
            }
            SessionEventKind::TurnDone | SessionEventKind::TurnAborted => self.turn_open = false,
            SessionEventKind::TurnError(failure) => {
                self.turn_open = false;
                transcript.fail(failure);
            }
        }
        Touched::ALL
    }
}
