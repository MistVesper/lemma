//! The Connect service handlers for `ProviderService`, `SessionService`, and
//! `AgentService`, assembled into one router over a database.

mod agent_event;
mod agent_rpc;
mod anthropic_enums;
mod anthropic_mapping;
mod app_state;
mod gemini_enums;
mod gemini_mapping;
mod openai_chat_enums;
mod openai_chat_mapping;
mod openai_responses_enums;
mod openai_responses_mapping;
mod openai_shared_mapping;
mod parse_id;
mod provider_mapping;
mod provider_rpc;
mod request_options_mapping;
mod router;
mod session_mapping;
mod session_rpc;

pub use router::router;
