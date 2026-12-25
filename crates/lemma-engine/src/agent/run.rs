use std::collections::VecDeque;
use std::sync::Arc;

use lemma_exec::tool::CancelToken;

use crate::agent::send_input::{QueueDelivery, QueuedInput};
use crate::agent::turn::Turn;

/// What an active session run works on and what is queued behind it.
#[derive(Debug)]
pub(crate) struct Run<A> {
    pub(crate) turn: Arc<Turn<A>>,
    pub(crate) steer: VecDeque<Arc<Turn<A>>>,
    pub(crate) follow_up: VecDeque<Arc<Turn<A>>>,
    /// Directories the tools of the run work in.
    pub(crate) directories: Arc<[String]>,
    /// Id of the shell that runs the commands of the run.
    pub(crate) shell: &'static str,
    /// Cancelled once the run is aborted; the work in flight observes the same token.
    pub(crate) cancel: CancelToken,
}

impl<A> Clone for Run<A> {
    fn clone(&self) -> Self {
        Self {
            turn: Arc::clone(&self.turn),
            steer: self.steer.clone(),
            follow_up: self.follow_up.clone(),
            directories: Arc::clone(&self.directories),
            shell: self.shell,
            cancel: self.cancel.clone(),
        }
    }
}

impl<A> Run<A> {
    /// Queued inputs in the order they run.
    pub(crate) fn queued(&self) -> Vec<QueuedInput> {
        let steer = self.steer.iter().map(|turn| (turn, QueueDelivery::Steer));
        let follow_up = self
            .follow_up
            .iter()
            .map(|turn| (turn, QueueDelivery::FollowUp));
        steer
            .chain(follow_up)
            .map(|(turn, delivery)| QueuedInput {
                message_id: turn.message_id,
                content: turn.content.clone(),
                provider_id: turn.provider_id,
                model: turn.model.clone(),
                delivery,
            })
            .collect()
    }

    pub(crate) fn has_queued(&self) -> bool {
        !(self.steer.is_empty() && self.follow_up.is_empty())
    }

    pub(crate) fn clear_queue(&mut self) {
        self.steer.clear();
        self.follow_up.clear();
    }
}
