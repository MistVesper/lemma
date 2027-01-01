//! What happens to calls when their caller leaves or the engine shuts down.

mod common;

use std::error::Error;

use common::{SilentVendor, assert_internal, call, open_engine};
use lemma_core::ApiFormat;
use lemma_core::wire::{GetDraftRequest, NewModelsRequest, Reply, Request, SetDraftRequest};
use lemma_engine::{CatalogRefresh, Engine};
use tokio::task;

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
        api_format: ApiFormat::GoogleGenerativeAi,
        base_url: String::new(),
        ids: Vec::new(),
    });

    engine.shutdown();
    for request in [
        set_draft("late"),
        Request::ListProviders,
        new_models.clone(),
    ] {
        assert_internal(&engine.call(request).await, SHUT_DOWN);
    }
    engine.close().await;
    for request in [set_draft("late"), Request::ListProviders, new_models] {
        assert_internal(&engine.call(request).await, SHUT_DOWN);
    }

    let reopened = Engine::open(&dir.0, CatalogRefresh::Disabled).await?;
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

    let reopened = Engine::open(&dir.0, CatalogRefresh::Disabled).await?;
    let draft = call!(reopened, GetDraft(GetDraftRequest { session_id: None }));
    assert_eq!(draft, "kept");
    reopened.close().await;
    Ok(())
}

#[tokio::test]
async fn a_network_call_ends_with_its_caller_or_the_engine() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let vendor = SilentVendor::start(&engine).await?;

    for request in [vendor.fetch_models(), vendor.check()] {
        let call = task::spawn(engine.call(request));
        vendor.request_arrived().await?;
        call.abort();
        vendor.request_left().await?;
    }

    let calls =
        [vendor.fetch_models(), vendor.check()].map(|request| task::spawn(engine.call(request)));
    for _ in &calls {
        vendor.request_arrived().await?;
    }
    engine.shutdown();
    for call in calls {
        assert_internal(&call.await?, SHUT_DOWN);
        vendor.request_left().await?;
    }
    engine.close().await;
    Ok(())
}
