//! What happens to calls when their caller leaves or the engine shuts down.

mod common;

use std::error::Error;
use std::future;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use common::{assert_internal, call, open_engine, serve};
use lemma_core::ApiFormat;
use lemma_core::wire::{
    CheckProviderRequest, CreateProviderRequest, FetchModelsRequest, GetDraftRequest, Model,
    NewModelsRequest, Reply, Request, SetDraftRequest,
};
use lemma_engine::Engine;
use tokio::sync::Notify;
use tokio::{task, time};

const SHUT_DOWN: &str = "the engine has shut down";

fn set_draft(text: &str) -> Request {
    Request::SetDraft(SetDraftRequest {
        session_id: None,
        text: text.to_owned(),
    })
}

#[tokio::test]
async fn calls_are_rejected_from_shutdown_on() -> Result<(), Box<dyn Error>> {
    let (dir, engine) = open_engine().await?;
    let new_models = Request::NewModels(NewModelsRequest {
        api_format: ApiFormat::Gemini,
        base_url: String::new(),
        ids: Vec::new(),
    });

    engine.shutdown();
    for request in [set_draft("late"), Request::ListSessions, new_models.clone()] {
        assert_internal(&engine.call(request).await, SHUT_DOWN);
    }
    engine.close().await;
    for request in [set_draft("late"), Request::ListSessions, new_models] {
        assert_internal(&engine.call(request).await, SHUT_DOWN);
    }

    let reopened = Engine::open(&dir.0).await?;
    let draft = call!(reopened, GetDraft(GetDraftRequest { session_id: None }));
    assert_eq!(draft, "", "no rejected call was carried out");
    reopened.close().await;
    Ok(())
}

#[tokio::test]
async fn a_write_whose_caller_left_is_finished_before_the_engine_closes()
-> Result<(), Box<dyn Error>> {
    let (dir, engine) = open_engine().await?;
    let mut write = Box::pin(engine.call(set_draft("kept")));
    assert!(futures::poll!(&mut write).is_pending(), "the write started");
    drop(write);

    engine.close().await;

    let reopened = Engine::open(&dir.0).await?;
    let draft = call!(reopened, GetDraft(GetDraftRequest { session_id: None }));
    assert_eq!(draft, "kept");
    reopened.close().await;
    Ok(())
}

/// Notifies when the request it belongs to is dropped.
struct Departure(Arc<Notify>);

impl Drop for Departure {
    fn drop(&mut self) {
        self.0.notify_one();
    }
}

/// Serves a vendor that never answers and reports each request that arrives and leaves.
async fn silent_vendor(arrived: Arc<Notify>, left: Arc<Notify>) -> Result<String, Box<dyn Error>> {
    let router = Router::new().fallback(move || {
        let departure = Departure(Arc::clone(&left));
        arrived.notify_one();
        async move {
            let _departure = departure;
            future::pending::<()>().await;
        }
    });
    serve(router).await
}

#[tokio::test]
async fn a_network_call_ends_with_its_caller_or_the_engine() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let (arrived, left) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    let base_url = silent_vendor(Arc::clone(&arrived), Arc::clone(&left)).await?;
    let provider = call!(
        engine,
        CreateProvider(CreateProviderRequest {
            identifier: "silent".to_owned(),
            name: String::new(),
            api_format: ApiFormat::OpenAiCompatible,
            base_url,
            api_key: "sk-1".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![Model {
                id: "m".to_owned(),
                name: String::new(),
                enabled: true,
                context_window: 1000,
                vendor: String::new(),
                release_date: String::new(),
                capabilities: Default::default(),
                params: Vec::new(),
            }],
        })
    );
    let fetch = Request::FetchModels(FetchModelsRequest {
        id: provider.id.clone(),
    });
    let check = Request::CheckProvider(CheckProviderRequest {
        id: provider.id,
        model: "m".to_owned(),
    });
    let within_five_seconds = |notify: Arc<Notify>| async move {
        time::timeout(Duration::from_secs(5), notify.notified()).await
    };

    for request in [fetch.clone(), check.clone()] {
        let call = task::spawn(engine.call(request));
        within_five_seconds(Arc::clone(&arrived)).await?;
        call.abort();
        within_five_seconds(Arc::clone(&left)).await?;
    }

    let calls = [fetch, check].map(|request| task::spawn(engine.call(request)));
    for _ in &calls {
        within_five_seconds(Arc::clone(&arrived)).await?;
    }
    engine.shutdown();
    for call in calls {
        assert_internal(&call.await?, SHUT_DOWN);
    }
    engine.close().await;
    Ok(())
}
