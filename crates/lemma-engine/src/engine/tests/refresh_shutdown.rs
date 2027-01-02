use std::error::Error;
use std::future::pending;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use std::{env, fs};

use bytes::Bytes;
use lemma_http::{BoxResponse, ByteStream, FakeTransport, HttpTransport, Revalidated};
use serde_json::Value;
use tokio::sync::Semaphore;
use tokio::time;
use uuid::Uuid;

use super::{CatalogRefresh, Engine, SHUTDOWN_WAIT};

/// Never answers, and counts the catalog requests that arrive and that are dropped again.
#[derive(Debug, Clone)]
struct SilentModelsDev {
    arrived: Arc<Semaphore>,
    left: Arc<Semaphore>,
}

struct Departure(Arc<Semaphore>);

impl Drop for Departure {
    fn drop(&mut self) {
        self.0.add_permits(1);
    }
}

impl FakeTransport for SilentModelsDev {
    fn post_stream(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _body: Bytes,
    ) -> BoxResponse<'_, ByteStream> {
        Box::pin(pending())
    }

    fn get_json(&self, _url: String, _headers: Vec<(String, String)>) -> BoxResponse<'_, Value> {
        Box::pin(pending())
    }

    fn get_bytes(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
    ) -> BoxResponse<'_, Bytes> {
        Box::pin(pending())
    }

    fn get_revalidated(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
        _etag: Option<String>,
    ) -> BoxResponse<'_, Revalidated> {
        let departure = Departure(Arc::clone(&self.left));
        self.arrived.add_permits(1);
        Box::pin(async move {
            let _departure = departure;
            pending().await
        })
    }
}

/// An engine over `dir` whose catalog refresh waits for the returned models.dev.
async fn open_refreshing(dir: &Path) -> Result<(Engine, SilentModelsDev), Box<dyn Error>> {
    let models_dev = SilentModelsDev {
        arrived: Arc::new(Semaphore::new(0)),
        left: Arc::new(Semaphore::new(0)),
    };
    let transport = HttpTransport::fake(models_dev.clone());
    let engine = Engine::open_over(dir, transport, CatalogRefresh::Background).await?;
    let arrived = time::timeout(Duration::from_secs(30), models_dev.arrived.acquire());
    arrived.await??.forget();
    assert_eq!(models_dev.left.available_permits(), 0, "in flight");
    Ok((engine, models_dev))
}

#[tokio::test]
async fn closing_cancels_a_catalog_refresh_in_flight_before_the_lock_is_free()
-> Result<(), Box<dyn Error>> {
    let dir = env::temp_dir().join(format!("lemma-refresh-shutdown-{}", Uuid::new_v4()));
    let (engine, models_dev) = open_refreshing(&dir).await?;

    time::timeout(SHUTDOWN_WAIT, engine.close()).await?;

    assert_eq!(models_dev.left.available_permits(), 1, "cancelled");
    let reopened = Engine::open(&dir, CatalogRefresh::Disabled).await?;
    reopened.close().await;
    assert!(!dir.join("cache").exists(), "nothing was written");
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

#[tokio::test]
async fn shutdown_alone_cancels_a_catalog_refresh_in_flight() -> Result<(), Box<dyn Error>> {
    let dir = env::temp_dir().join(format!("lemma-refresh-shutdown-{}", Uuid::new_v4()));
    let (engine, models_dev) = open_refreshing(&dir).await?;

    engine.shutdown();

    let left = time::timeout(SHUTDOWN_WAIT, models_dev.left.acquire());
    left.await??.forget();
    engine.close().await;
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}
