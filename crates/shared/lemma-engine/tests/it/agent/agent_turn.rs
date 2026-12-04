//! Turns an `Agent` assembles from the provider and web settings.

use std::error::Error;
use std::sync::Arc;

use futures::StreamExt;
use lemma_engine::adapter::ReqwestTransport;
use lemma_engine::agent::{Agent, AgentError, TurnRequest};
use lemma_engine::db;
use lemma_engine::model::{ApiFormat, Connector, Endpoint, ModelError};
use lemma_engine::provider::{CreateCustomInput, ProviderModel, ProviderService, UpdateWebInput, WebProviderKind};
use lemma_engine::session::{BranchTarget, SessionService};
use uuid::Uuid;

use super::common::{Requests, Scripted};
use crate::common::DataDir;

/// Hands out models that answer nothing and share one request log.
struct ScriptedConnector(Requests);

impl Connector for ScriptedConnector {
    type Adapter = Scripted;

    fn connect(&self, _endpoint: Endpoint) -> Scripted {
        Scripted::new(Vec::new(), Arc::clone(&self.0))
    }

    async fn list_models(&self, _endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        Ok(Vec::new())
    }
}

#[tokio::test]
async fn web_tools_follow_the_enabled_backends_and_broken_stores_fail_the_start() -> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let requests = Requests::default();
    let providers =
        Arc::new(ProviderService::new(db.clone(), "test-secret-key", ScriptedConnector(Arc::clone(&requests))));
    let model = ProviderModel { id: "model-a".into(), tool_calling: true };
    let provider = providers
        .create_custom(CreateCustomInput {
            api_format: ApiFormat::OpenAiCompatible,
            identifier: "main".into(),
            name: "Main".into(),
            base_url: "https://api.example.com/v1".into(),
            api_key: "sk-test".into(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![model],
        })
        .await?;
    let sessions = SessionService::new(db.clone());
    let workspaces = DataDir::new();
    let agent = Agent::new(sessions.clone(), Arc::clone(&providers), workspaces.0.clone(), ReqwestTransport::new());
    let request = |session_id| TurnRequest {
        session_id,
        provider_id: provider.id,
        model: "model-a".into(),
        content: "hi".into(),
        branch: BranchTarget::ActiveLeaf,
    };
    let builtin = ["read_file", "write_file", "bash"];
    let cases = [
        ("native fetch by default", None, [&builtin[..], &["web_fetch"]].concat()),
        ("every backend enabled", Some(true), [&builtin[..], &["web_search", "web_fetch"]].concat()),
        ("every backend disabled", Some(false), builtin.to_vec()),
    ];

    for (case, enabled, expected) in cases {
        for web in providers.list_web().await? {
            let update = match enabled {
                Some(true) if web.kind != WebProviderKind::Native => {
                    UpdateWebInput { api_key: Some("web-test-key".into()), enabled: Some(true) }
                }
                Some(false) => UpdateWebInput { api_key: None, enabled: Some(false) },
                _ => continue,
            };
            providers.update_web(web.id, update).await?;
        }
        let session_id = sessions.create(None).await?.id;
        agent.start(request(session_id)).await?.collect::<Vec<_>>().await;

        let offered = requests.lock().unwrap().pop().ok_or("no model request")?.tools;
        assert_eq!(offered.iter().map(|tool| tool.name.as_str()).collect::<Vec<_>>(), expected, "{case}");
        let search = offered.iter().find(|tool| tool.name == "web_search");
        assert!(search.is_none_or(|tool| tool.description.contains("Exa")), "{case}: {search:?}");
    }

    let session_id = sessions.create(None).await?.id;
    sqlx::query("DROP TABLE web_providers").execute(&db).await?;
    assert!(matches!(agent.start(request(session_id)).await, Err(AgentError::Provider(_))), "broken web providers");
    sqlx::query("DROP TABLE messages").execute(&db).await?;
    sqlx::query("DROP TABLE sessions").execute(&db).await?;
    assert!(matches!(agent.start(request(Uuid::new_v4())).await, Err(AgentError::Store(_))), "broken sessions");
    Ok(())
}
