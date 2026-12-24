use lemma_core::wire::{Environment, UpdateEnvironmentRequest};
use lemma_core::{Connector, Failure};

use crate::request::request_failure::from_environment;

use super::RequestHandler;

impl<C: Connector> RequestHandler<C> {
    pub(super) async fn get_environment(&self) -> Environment {
        self.environment.get().await
    }

    pub(super) async fn update_environment(
        &self,
        request: &UpdateEnvironmentRequest,
    ) -> Result<Environment, Failure> {
        let updated = self
            .environment
            .update(&request.extra_path, &request.variables)
            .await;
        updated.map_err(from_environment)
    }
}
