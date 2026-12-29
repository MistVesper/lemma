//! JSON line connections over the `/rpc` WebSocket of a listening daemon: who
//! may open one, what travels over it, and what ends it.

mod common;

use std::error::Error;
use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use axum::http::{HeaderValue, StatusCode, header};
use common::{DataDir, open_engine};
use futures::{SinkExt, StreamExt};
use lemma_engine::Engine;
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{Error as SocketError, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

const PATIENCE: Duration = Duration::from_secs(10);

struct Daemon {
    address: SocketAddr,
    engine: Engine,
    stop: oneshot::Sender<()>,
    server: JoinHandle<io::Result<()>>,
    _dir: DataDir,
}

impl Daemon {
    async fn start() -> Result<Self, Box<dyn Error>> {
        let (dir, engine) = open_engine().await?;
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let (stop, stopped) = oneshot::channel::<()>();
        let server = tokio::spawn(lemma_daemon::serve(listener, engine.clone(), async {
            stopped.await.ok();
        }));
        Ok(Self {
            address,
            engine,
            stop,
            server,
            _dir: dir,
        })
    }

    async fn open(&self, origins: &[&str]) -> Result<Client, Box<dyn Error>> {
        let mut request = format!("ws://{}/rpc", self.address).into_client_request()?;
        for origin in origins {
            let origin = HeaderValue::from_str(origin)?;
            request.headers_mut().append(header::ORIGIN, origin);
        }
        let (socket, _) = connect_async(request).await?;
        Ok(Client(socket))
    }

    /// The status a page of `origins` gets instead of a WebSocket.
    async fn refusal(&self, origins: &[&str]) -> Result<StatusCode, Box<dyn Error>> {
        match self.open(origins).await {
            Ok(_) => Err(format!("{origins:?} opened a socket").into()),
            Err(error) => match error.downcast_ref::<SocketError>() {
                Some(SocketError::Http(response)) => Ok(response.status()),
                _ => Err(error),
            },
        }
    }
}

struct Client(WebSocketStream<MaybeTlsStream<TcpStream>>);

impl Client {
    async fn send(&mut self, frame: Value) -> Result<(), Box<dyn Error>> {
        Ok(self.0.send(Message::text(frame.to_string())).await?)
    }

    async fn next(&mut self) -> Result<Value, Box<dyn Error>> {
        match time::timeout(PATIENCE, self.0.next()).await? {
            Some(Ok(Message::Text(line))) => Ok(serde_json::from_str(&line)?),
            other => Err(format!("no line: {other:?}").into()),
        }
    }

    /// The value the engine answers call `id` with.
    async fn call(
        &mut self,
        id: i64,
        method: &str,
        params: Value,
    ) -> Result<Value, Box<dyn Error>> {
        self.send(json!({ "id": id, "method": method, "params": params }))
            .await?;
        let answer = self.next().await?;
        if answer["id"] != id || answer["result"]["case"] != method {
            return Err(format!("{method} answered {answer}").into());
        }
        Ok(answer["result"]["value"].clone())
    }

    /// Whether the engine lists `count` sessions, read from watch `id`, which is then free.
    async fn has_sessions(&mut self, id: i64, count: usize) -> Result<bool, Box<dyn Error>> {
        self.send(json!({ "id": id, "method": "watchSessions" }))
            .await?;
        let list = self.next().await?;
        self.send(json!({ "id": id, "cancel": true })).await?;
        let sessions = list["batch"]["value"]["sessions"].as_array();
        Ok(list["id"] == id && sessions.map(Vec::len) == Some(count))
    }

    /// Creates a provider whose requests reach `vendor`, and returns the id of its endpoint.
    async fn create_provider(
        &mut self,
        id: i64,
        vendor: &TcpListener,
    ) -> Result<Value, Box<dyn Error>> {
        let provider = json!({
            "id": "silent",
            "name": "",
            "apiFormat": "openai-chat-completions",
            "baseUrl": format!("http://{}", vendor.local_addr()?),
            "apiKey": "sk-1",
            "apiPath": "",
            "models": [{
                "id": "m",
                "name": "m",
                "enabled": true,
                "contextWindow": 1000,
                "vendor": "",
                "releaseDate": "",
                "capabilities": {},
                "params": [],
            }],
        });
        let created = self.call(id, "createProvider", provider).await?;
        Ok(created["endpoints"][0]["id"].clone())
    }
}

#[tokio::test]
async fn a_client_without_an_origin_or_of_the_same_origin_connects() -> Result<(), Box<dyn Error>> {
    let daemon = Daemon::start().await?;
    let same = format!("http://{}", daemon.address);

    for origins in [&[] as &[&str], &[&same]] {
        let mut client = daemon.open(origins).await?;

        assert!(client.has_sessions(1, 0).await?, "{origins:?}");
    }
    daemon.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_page_of_any_other_origin_is_forbidden() -> Result<(), Box<dyn Error>> {
    let daemon = Daemon::start().await?;
    let address = daemon.address;
    let port = address.port();
    let same = format!("http://{address}");

    for origin in [
        "null",
        "",
        "not an origin",
        "http://",
        &address.to_string(),
        "http://127.0.0.1",
        &format!("http://127.0.0.1:{}", port ^ 1),
        &format!("http://localhost:{port}"),
        &format!("http://evil.example:{port}"),
        "app://lemma",
    ] {
        assert_eq!(
            daemon.refusal(&[origin]).await?,
            StatusCode::FORBIDDEN,
            "{origin:?}"
        );
    }
    assert_eq!(
        daemon.refusal(&[&same, &same]).await?,
        StatusCode::FORBIDDEN,
        "a repeated header"
    );
    daemon.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn one_socket_carries_calls_watches_pulls_and_cancels() -> Result<(), Box<dyn Error>> {
    let daemon = Daemon::start().await?;
    let vendor = TcpListener::bind("127.0.0.1:0").await?;
    let mut client = daemon.open(&[]).await?;
    let endpoint_id = client.create_provider(1, &vendor).await?;
    let session = client.call(2, "createSession", json!({})).await?;
    let input = json!({
        "sessionId": session["id"],
        "content": "hi",
        "endpointId": endpoint_id,
        "model": "m",
        "delivery": "start",
        "branch": { "case": "activeLeaf" },
        "webSearchMode": "off",
        "params": { "case": "modelDefaults" },
    });
    let sent = client.call(3, "sendInput", input).await?;

    client
        .send(json!({ "id": 4, "method": "watchSessions" }))
        .await?;
    let running = client.next().await?;
    assert_eq!(running["id"], 4, "{running}");
    assert_eq!(
        running["batch"]["value"]["sessions"][0]["activeMessageId"], sent["messageId"],
        "{running}"
    );

    client
        .send(
            json!({ "id": 5, "method": "abortSession", "params": { "sessionId": session["id"] } }),
        )
        .await?;
    let aborted = client.next().await?;
    assert_eq!(
        aborted["result"]["case"], "abortSession",
        "no batch without a pull: {aborted}"
    );
    client.send(json!({ "id": 4, "pull": true })).await?;
    let ended = client.next().await?;
    assert_eq!(
        ended["batch"]["value"]["sessions"][0]["lastRun"]["outcome"]["case"], "aborted",
        "{ended}"
    );

    client.send(json!({ "id": 4, "cancel": true })).await?;
    assert!(client.has_sessions(4, 1).await?, "a cancelled id is free");
    daemon.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_socket_that_closes_ends_its_calls() -> Result<(), Box<dyn Error>> {
    let daemon = Daemon::start().await?;
    let vendor = TcpListener::bind("127.0.0.1:0").await?;
    let mut client = daemon.open(&[]).await?;
    let endpoint_id = client.create_provider(1, &vendor).await?;
    client
        .send(json!({ "id": 2, "method": "fetchModels", "params": { "endpointId": endpoint_id } }))
        .await?;
    let (mut request, _) = time::timeout(PATIENCE, vendor.accept()).await??;

    client.0.close(None).await?;

    let mut received = Vec::new();
    let _ = time::timeout(PATIENCE, request.read_to_end(&mut received)).await?;
    daemon.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_socket_that_closes_frees_the_session_it_controls() -> Result<(), Box<dyn Error>> {
    let daemon = Daemon::start().await?;
    let mut writer = daemon.open(&[]).await?;
    let mut observer = daemon.open(&[]).await?;
    let session = writer.call(1, "createSession", json!({})).await?;
    assert_eq!(session["control"], "yours", "{session}");
    observer
        .send(json!({ "id": 1, "method": "watchSessions" }))
        .await?;
    let listed = observer.next().await?;
    assert_eq!(
        listed["batch"]["value"]["sessions"][0]["control"], "elsewhere",
        "{listed}"
    );

    writer.0.close(None).await?;

    observer.send(json!({ "id": 1, "pull": true })).await?;
    let freed = observer.next().await?;
    assert_eq!(
        freed["batch"]["value"]["sessions"][0]["control"], "free",
        "{freed}"
    );
    daemon.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_client_that_closes_its_socket_gets_a_close_frame_back() -> Result<(), Box<dyn Error>> {
    let daemon = Daemon::start().await?;
    let mut client = daemon.open(&[]).await?;
    assert!(client.has_sessions(1, 0).await?, "the socket is in use");

    client.0.close(None).await?;

    let last = time::timeout(PATIENCE, client.0.next()).await?;
    assert!(matches!(last, Some(Ok(Message::Close(_)))), "{last:?}");
    daemon.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_line_that_breaks_the_protocol_closes_the_socket() -> Result<(), Box<dyn Error>> {
    let daemon = Daemon::start().await?;
    let mut client = daemon.open(&[]).await?;

    client.send(json!({ "id": 1, "method": "unknown" })).await?;

    let last = time::timeout(PATIENCE, client.0.next()).await?;
    assert!(matches!(last, Some(Ok(Message::Close(_)))), "{last:?}");
    daemon.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn engine_shutdown_closes_open_sockets_and_lets_the_server_end() -> Result<(), Box<dyn Error>>
{
    let daemon = Daemon::start().await?;
    let mut client = daemon.open(&[]).await?;
    client
        .send(json!({ "id": 1, "method": "watchSessions" }))
        .await?;
    let list = client.next().await?;
    assert_eq!(
        list["batch"]["value"],
        json!({ "reset": true, "sessions": [], "deleted": [] })
    );

    daemon.engine.shutdown();

    let last = time::timeout(PATIENCE, client.0.next()).await?;
    assert!(matches!(last, Some(Ok(Message::Close(_)))), "{last:?}");
    daemon
        .stop
        .send(())
        .map_err(|()| "the server ended early")?;
    time::timeout(PATIENCE, daemon.server).await???;
    daemon.engine.close().await;
    Ok(())
}
