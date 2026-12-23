use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use futures::stream::{SplitSink, SplitStream};
use futures::{SinkExt, StreamExt};
use lemma_engine::{ClientConnection, Engine};

pub(crate) async fn connect(State(engine): State<Engine>, upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(|socket| relay(engine, socket))
}

/// Carries each line as one text message until either side ends. The two
/// directions run independently, so a client that reads slowly is still heard.
async fn relay(engine: Engine, socket: WebSocket) {
    let connection = ClientConnection::open(engine);
    let (outgoing, incoming) = socket.split();
    tokio::select! {
        () = send_lines(&connection, outgoing) => {}
        () = receive_lines(&connection, incoming) => {}
    }
}

async fn send_lines(connection: &ClientConnection, mut outgoing: SplitSink<WebSocket, Message>) {
    while let Some(line) = connection.next().await {
        if outgoing.send(Message::text(line)).await.is_err() {
            return;
        }
    }
    let _ = outgoing.send(Message::Close(None)).await;
}

async fn receive_lines(connection: &ClientConnection, mut incoming: SplitStream<WebSocket>) {
    while let Some(Ok(message)) = incoming.next().await {
        if let Message::Text(line) = message {
            connection.receive(line.as_str().to_owned());
        }
    }
}
