use crate::activity::Activity;
use crate::client_failure::ClientFailure;
use crate::question::Question;
use crate::run::{Cursor, Link, Run};
use crate::surface_effect::SurfaceEffect;
use crate::surface_input::{EffectFailure, WatchBatch};
use crate::touched::Touched;

use super::SessionSurface;

impl SessionSurface {
    /// Watches the active run from its first event.
    pub(super) fn begin_run(&mut self) {
        let link = self.outbox.watch(&self.session_id, Cursor::default());
        self.activity = Activity::Running(Run::new(link));
    }

    /// Shows `question`, whose turn the engine started, and watches its run.
    pub(super) fn follow(&mut self, question: Question) {
        self.transcript.ask(question);
        self.begin_run();
    }

    pub(super) fn frame_arrived(&mut self, batch: WatchBatch) -> Touched {
        let WatchBatch { ticket, frame } = batch;
        let Some(run) = self.activity.run_linked(Link::Watching(ticket)) else {
            return Touched::NOTHING;
        };
        run.failures = 0;
        if frame.reset {
            run.cursor = None;
            run.link = Link::Reloading;
            self.outbox.push(SurfaceEffect::StopWatch(ticket));
            self.list_messages();
            return Touched::NOTHING;
        }
        let cursor = run.cursor.get_or_insert_default();
        cursor.epoch = frame.epoch;
        if let Some(last) = frame.events.last() {
            cursor.after_seq = last.seq;
        }
        let mut touched = Touched::NOTHING;
        for event in frame.events {
            touched = touched.and(run.apply(event, &mut self.transcript));
        }
        if !run.has_ended() {
            return touched;
        }
        let successor = run.successor.take();
        self.outbox.push(SurfaceEffect::StopWatch(ticket));
        self.finish_run(successor);
        Touched::ALL
    }

    /// The engine ends a watch after the last event of the run, on which the surface has already
    /// stopped it. An end before that event says nothing about the run, so the messages are
    /// loaded again.
    pub(super) fn watch_ended(&mut self, ticket: i32) {
        if let Some(run) = self.activity.run_linked(Link::Watching(ticket)) {
            run.cursor = None;
            run.retry(&mut self.outbox);
        }
    }

    pub(super) fn watch_failed(&mut self, failed: EffectFailure) {
        let link = Link::Watching(failed.ticket);
        if self.activity.run_linked(link).is_some() {
            self.recover_run(failed.failure);
        }
    }

    pub(super) fn retry_elapsed(&mut self, ticket: i32) {
        let Some(run) = self.activity.run_linked(Link::Retrying(ticket)) else {
            return;
        };
        if let Some(cursor) = run.cursor {
            run.link = self.outbox.watch(&self.session_id, cursor);
        } else {
            run.link = Link::Reloading;
            self.list_messages();
        }
    }

    /// Tries to reach the run again after a delay when that can help, and ends it with `failure`
    /// otherwise.
    pub(super) fn recover_run(&mut self, failure: ClientFailure) {
        if let Activity::Running(run) = &mut self.activity
            && failure.clears_on_retry()
        {
            run.retry(&mut self.outbox);
            return;
        }
        self.activity = Activity::Idle;
        self.transcript.failure = Some(failure);
    }

    /// Ends the run, then follows the turn of `successor` unless its question already settled.
    pub(super) fn finish_run(&mut self, successor: Option<Question>) {
        self.activity = Activity::Idle;
        let is_new = |question: &Question| {
            let id = question.id.as_deref();
            id.is_some_and(|id| self.transcript.tree.find(id).is_none())
        };
        if let Some(question) = successor.filter(is_new) {
            self.follow(question);
        }
    }
}
