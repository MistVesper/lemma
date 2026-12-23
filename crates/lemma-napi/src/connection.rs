use std::sync::Arc;

use lemma_engine::ClientConnection;
use napi_derive::napi;

/// One client connected to an [`Engine`](crate::Engine).
#[napi]
#[derive(Debug)]
pub struct Connection {
    client: Arc<ClientConnection>,
}

impl Connection {
    pub(crate) fn new(client: Arc<ClientConnection>) -> Self {
        Self { client }
    }
}

#[napi]
impl Connection {
    /// Handles one line from the client; an ended connection ignores it.
    #[napi]
    pub fn send(&self, line: String) {
        self.client.receive(line);
    }

    /// Ends the connection with its calls and watches.
    #[napi]
    pub fn close(&self) {
        self.client.close();
    }
}
