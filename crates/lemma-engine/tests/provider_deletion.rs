//! Provider deletion next to the sessions that used the provider.

mod common;

use std::error::Error;

use chrono::DateTime;
use lemma_ai::LlmClient;
use lemma_core::{ApiFormat, Message as CoreMessage, ModelCapabilities, StopReason};
use lemma_http::HttpTransport;
use lemma_provider::{CreateProviderInput, ProviderModel, ProviderService};
use lemma_session::{Message, MessageStatus, SessionService};
use uuid::Uuid;

use crate::common::{DataDir, append_logged, logged_messages, text_block};

#[tokio::test]
async fn deleting_a_provider_keeps_the_messages_and_sessions_that_used_it()
-> Result<(), Box<dyn Error>> {
    let data = DataDir::new();
    let providers = {
        let transport = HttpTransport::new()?;
        ProviderService::open(&data.0, LlmClient::new(transport.clone()), transport)?
    };
    let sessions = SessionService::open(&data.0).await?;
    let provider = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiChatCompletions,
            id: "main".to_owned(),
            name: "Main".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-original".to_owned(),
            api_path: String::new(),
            models: vec![ProviderModel {
                id: "model-a".to_owned(),
                name: "model-a".to_owned(),
                enabled: true,
                context_window: Some(128_000),
                vendor: String::new(),
                release_date: String::new(),
                capabilities: ModelCapabilities::default(),
                params: Vec::new(),
            }],
        })
        .await?;
    let session = sessions.create(Vec::new(), None).await?;
    let answer = Message {
        id: Uuid::new_v4(),
        parent_id: None,
        body: CoreMessage::Assistant {
            content: vec![text_block("hello")],
            stop_reason: StopReason::Stop,
            usage: None,
        },
        context_update: None,
        status: MessageStatus::Done,
        failure: None,
        endpoint_id: Some(provider.endpoints[0].id.clone()),
        model: Some("model-a".to_owned()),
        api_format: Some(ApiFormat::OpenAiChatCompletions),
        label: None,
        created_at: DateTime::UNIX_EPOCH,
    };
    let answer_id = answer.id;
    append_logged(&sessions, session.id, &[&answer]).await?;

    providers.delete(&provider.id).await?;

    let messages = logged_messages(&sessions, session.id).await?;
    let [kept] = messages.as_slice() else {
        return Err(format!("expected one message: {messages:?}").into());
    };
    assert_eq!(kept.id, answer_id);
    assert_eq!(
        kept.endpoint_id.as_deref(),
        Some("main:openai-chat-completions")
    );
    assert_eq!(kept.model.as_deref(), Some("model-a"));
    assert_eq!(kept.api_format, Some(ApiFormat::OpenAiChatCompletions));
    assert!(sessions.find(session.id).is_some(), "session kept");
    Ok(())
}
