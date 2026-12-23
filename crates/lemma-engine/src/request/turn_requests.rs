use lemma_core::wire::{self, SendInputReply};
use lemma_core::{Connector, Failure};

use crate::agent::{BranchTarget, InputDelivery, InputDisposition, SendInputRequest};
use crate::request::request_failure::{from_agent, parse_id};

use super::RequestHandler;

impl<C: Connector> RequestHandler<C> {
    pub(super) async fn send_input(
        &self,
        request: wire::SendInputRequest,
    ) -> Result<SendInputReply, Failure> {
        let delivery = match request.delivery {
            wire::InputDelivery::Start => InputDelivery::Start,
            wire::InputDelivery::Steer => InputDelivery::Steer,
            wire::InputDelivery::FollowUp => InputDelivery::FollowUp,
        };
        let branch = match &request.branch {
            wire::BranchTarget::ActiveLeaf => BranchTarget::ActiveLeaf,
            wire::BranchTarget::Root => BranchTarget::Root,
            wire::BranchTarget::Message(id) => BranchTarget::Message(parse_id(id)?),
        };
        let input = SendInputRequest {
            session_id: parse_id(&request.session_id)?,
            provider_id: parse_id(&request.provider_id)?,
            model: request.model,
            content: request.content,
            delivery,
            branch,
            web_search_mode: request.web_search_mode,
            params: request.params,
        };
        let accepted = self.agent.send_input(input).await.map_err(from_agent)?;
        let disposition = match accepted.disposition {
            InputDisposition::Started => wire::InputDisposition::Started,
            InputDisposition::QueuedSteer => wire::InputDisposition::QueuedSteer,
            InputDisposition::QueuedFollowUp => wire::InputDisposition::QueuedFollowUp,
        };
        Ok(SendInputReply {
            message_id: accepted.message_id.to_string(),
            disposition,
        })
    }

    pub(super) async fn abort_session(&self, session_id: &str) -> Result<(), Failure> {
        self.agent.abort_session(parse_id(session_id)?).await;
        Ok(())
    }
}
