#![deny(clippy::wildcard_enum_match_arm)]

use lemma_core::wire::{Request, SetMessageLabelRequest, SetSessionLeafRequest};

use crate::input_rejection::InputRejection;
use crate::outbox::PendingCall;
use crate::rewind::Rewind;
use crate::surface_effect::SurfaceEffect;
use crate::surface_input::{LabelInput, RewindInput};

use super::SessionSurface;
use super::lifecycle::Lifecycle;

impl SessionSurface {
    /// Moves the active leaf above a question and puts its text into the composer. A further
    /// rewind keeps the leaf and the draft from before the first one.
    ///
    /// # Errors
    ///
    /// Why the session cannot be rewound to the question.
    pub(super) fn start_rewind(&mut self, input: RewindInput) -> Result<(), InputRejection> {
        self.ensure_free()?;
        let tree = &mut self.transcript.tree;
        let (text, parent_id) = tree
            .question(&input.question_id)
            .ok_or(InputRejection::UnknownMessage)?;
        let (leaf_id, draft) = match self.lifecycle.take_rewind() {
            Some(first) => (first.leaf_id, first.draft),
            None => (tree.leaf_id().map(str::to_owned), input.draft),
        };
        tree.select(parent_id.as_deref());
        self.transcript.drop_remains();
        self.lifecycle = Lifecycle::Ready {
            rewind: Some(Rewind {
                leaf_id,
                parent_id,
                draft,
            }),
        };
        self.outbox.push(SurfaceEffect::ReplaceDraft(text));
        Ok(())
    }

    pub(super) fn cancel_rewind(&mut self) {
        if let Some(rewind) = self.lifecycle.take_rewind() {
            self.transcript.tree.select(rewind.leaf_id.as_deref());
            self.outbox.push(SurfaceEffect::ReplaceDraft(rewind.draft));
        }
    }

    /// Applies a pending `rewind` to messages loaded again.
    pub(super) fn resume_rewind(&mut self, rewind: Rewind) {
        let tree = &mut self.transcript.tree;
        let leaf_id = tree.leaf_id().map(str::to_owned);
        tree.select(rewind.parent_id.as_deref());
        self.lifecycle = Lifecycle::Ready {
            rewind: Some(Rewind { leaf_id, ..rewind }),
        };
    }

    /// # Errors
    ///
    /// Why the message cannot become the active leaf.
    pub(super) fn select_leaf(&mut self, message_id: String) -> Result<(), InputRejection> {
        self.ensure_free()?;
        self.ensure_known(&message_id)?;
        self.cancel_rewind();
        let request = SetSessionLeafRequest {
            session_id: self.session_id.clone(),
            leaf_id: Some(message_id),
        };
        self.outbox
            .call(Request::SetSessionLeaf(request), PendingCall::SelectLeaf);
        Ok(())
    }

    pub(super) fn leaf_selected(&mut self, leaf_id: Option<&str>) {
        self.transcript.drop_remains();
        self.transcript.tree.select(leaf_id);
    }

    /// # Errors
    ///
    /// Why the message cannot be labeled; a label does not wait for the session to be idle.
    pub(super) fn set_label(&mut self, input: LabelInput) -> Result<(), InputRejection> {
        self.ensure_controlled()?;
        self.ensure_known(&input.message_id)?;
        let request = SetMessageLabelRequest {
            session_id: self.session_id.clone(),
            message_id: input.message_id,
            label: input.label.trim().to_owned(),
        };
        self.outbox
            .call(Request::SetMessageLabel(request), PendingCall::SetLabel);
        Ok(())
    }

    fn ensure_known(&self, message_id: &str) -> Result<(), InputRejection> {
        match self.transcript.tree.find(message_id) {
            Some(_) => Ok(()),
            None => Err(InputRejection::UnknownMessage),
        }
    }
}
