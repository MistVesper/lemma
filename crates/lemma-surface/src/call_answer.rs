use lemma_core::wire::{
    ListMessagesReply, Message, Reply, SendInputReply, Session, SessionControl,
};

use crate::outbox::PendingCall;

/// A call with the reply its request has.
#[derive(Debug)]
pub(crate) enum CallAnswer {
    Loaded(ListMessagesReply),
    /// Who controls the session a surface left before its first load was answered.
    LoadAbandoned(SessionControl),
    Started(SendInputReply),
    Queued {
        text: String,
        reply: SendInputReply,
    },
    Aborted,
    LeafSelected(Session),
    Labeled(Box<Message>),
    ControlTaken(Session),
    ControlReclaimed(Session),
}

/// A reply that answers another request than the one of `call`.
#[derive(Debug)]
pub(crate) struct MismatchedReply {
    pub(crate) call: PendingCall,
}

impl PendingCall {
    /// Pairs the call with `reply`.
    ///
    /// # Errors
    ///
    /// [`MismatchedReply`] with the call when `reply` answers another request.
    pub(crate) fn pair(self, reply: Reply) -> Result<CallAnswer, MismatchedReply> {
        match self {
            Self::Load => match reply {
                Reply::ListMessages(reply) => Ok(CallAnswer::Loaded(reply)),
                _ => Err(MismatchedReply { call: Self::Load }),
            },
            Self::AbandonedLoad => match reply {
                Reply::ListMessages(reply) => Ok(CallAnswer::LoadAbandoned(reply.control)),
                _ => Err(MismatchedReply {
                    call: Self::AbandonedLoad,
                }),
            },
            Self::Start(start) => match reply {
                Reply::SendInput(reply) => Ok(CallAnswer::Started(reply)),
                _ => Err(MismatchedReply {
                    call: Self::Start(start),
                }),
            },
            Self::Queue(text) => match reply {
                Reply::SendInput(reply) => Ok(CallAnswer::Queued { text, reply }),
                _ => Err(MismatchedReply {
                    call: Self::Queue(text),
                }),
            },
            Self::Abort => match reply {
                Reply::AbortSession => Ok(CallAnswer::Aborted),
                _ => Err(MismatchedReply { call: Self::Abort }),
            },
            Self::SelectLeaf => match reply {
                Reply::SetSessionLeaf(session) => Ok(CallAnswer::LeafSelected(session)),
                _ => Err(MismatchedReply {
                    call: Self::SelectLeaf,
                }),
            },
            Self::SetLabel => match reply {
                Reply::SetMessageLabel(message) => Ok(CallAnswer::Labeled(Box::new(message))),
                _ => Err(MismatchedReply {
                    call: Self::SetLabel,
                }),
            },
            Self::TakeControl => match reply {
                Reply::TakeControl(session) => Ok(CallAnswer::ControlTaken(session)),
                _ => Err(MismatchedReply {
                    call: Self::TakeControl,
                }),
            },
            Self::ReclaimControl => match reply {
                Reply::TakeControl(session) => Ok(CallAnswer::ControlReclaimed(session)),
                _ => Err(MismatchedReply {
                    call: Self::ReclaimControl,
                }),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::outbox::Start;

    use super::*;

    #[test]
    fn every_call_refuses_the_reply_to_another_request_and_comes_back() {
        let start = Start {
            leaf_id: Some("a1".to_owned()),
            rewind: None,
            typed: true,
        };
        for call in [
            PendingCall::Load,
            PendingCall::AbandonedLoad,
            PendingCall::Start(start),
            PendingCall::Queue("text".to_owned()),
            PendingCall::Abort,
            PendingCall::SelectLeaf,
            PendingCall::SetLabel,
            PendingCall::TakeControl,
            PendingCall::ReclaimControl,
        ] {
            let expected = format!("{call:?}");

            let paired = call.pair(Reply::DeleteSession);

            let Err(MismatchedReply { call }) = paired else {
                panic!("{expected} took a foreign reply");
            };
            assert_eq!(format!("{call:?}"), expected);
        }
    }
}
