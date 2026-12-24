use lemma_core::wire::{Request, SetMessageLabelRequest, SetSessionLeafRequest};

use crate::outbox::PendingCall;
use crate::rewind::Rewind;
use crate::surface_effect::SurfaceEffect;
use crate::surface_input::{LabelInput, RewindInput};
use crate::surface_status::SurfacePhase;

use super::SessionSurface;

impl SessionSurface {
    /// Moves the active leaf above a question and puts its text into the composer. A further
    /// rewind keeps the leaf and the draft from before the first one.
    pub(super) fn start_rewind(&mut self, input: RewindInput) {
        if !self.is_free() {
            return;
        }
        let tree = &mut self.transcript.tree;
        let Some((text, parent_id)) = tree.question(&input.question_id) else {
            return;
        };
        let (leaf_id, draft) = match self.rewind.take() {
            Some(first) => (first.leaf_id, first.draft),
            None => (tree.leaf_id().map(str::to_owned), input.draft),
        };
        tree.select(parent_id.as_deref());
        self.transcript.drop_remains();
        self.rewind = Some(Rewind {
            leaf_id,
            parent_id,
            draft,
        });
        self.outbox.push(SurfaceEffect::ReplaceDraft(text));
    }

    pub(super) fn cancel_rewind(&mut self) {
        if let Some(rewind) = self.rewind.take() {
            self.transcript.tree.select(rewind.leaf_id.as_deref());
            self.outbox.push(SurfaceEffect::ReplaceDraft(rewind.draft));
        }
    }

    /// Applies the pending rewind to messages loaded again.
    pub(super) fn resume_rewind(&mut self) {
        if let Some(rewind) = &mut self.rewind {
            let tree = &mut self.transcript.tree;
            rewind.leaf_id = tree.leaf_id().map(str::to_owned);
            tree.select(rewind.parent_id.as_deref());
        }
    }

    pub(super) fn select_leaf(&mut self, message_id: String) {
        if !self.is_free() || self.transcript.tree.find(&message_id).is_none() {
            return;
        }
        self.cancel_rewind();
        let request = SetSessionLeafRequest {
            session_id: self.session_id.clone(),
            leaf_id: Some(message_id),
        };
        self.outbox
            .call(Request::SetSessionLeaf(request), PendingCall::SelectLeaf);
    }

    pub(super) fn leaf_selected(&mut self, leaf_id: Option<&str>) {
        self.transcript.drop_remains();
        self.transcript.tree.select(leaf_id);
    }

    pub(super) fn set_label(&mut self, input: LabelInput) {
        let is_known = self.transcript.tree.find(&input.message_id).is_some();
        if self.phase != SurfacePhase::Ready || !self.is_active() || !is_known {
            return;
        }
        let request = SetMessageLabelRequest {
            session_id: self.session_id.clone(),
            message_id: input.message_id,
            label: input.label.trim().to_owned(),
        };
        self.outbox
            .call(Request::SetMessageLabel(request), PendingCall::SetLabel);
    }
}
