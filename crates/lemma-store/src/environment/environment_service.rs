use std::path::Path;

use lemma_core::wire::{Environment, ShellOption, UpdateEnvironmentRequest};

use crate::json_file::JsonFile;

use super::environment_error::EnvironmentError;
use super::environment_rules::{valid_extra_path, valid_shell, valid_variables};
use super::stored_environment::StoredEnvironment;

/// Execution environment service over `environment.json`.
#[derive(Debug)]
pub struct EnvironmentService {
    settings: JsonFile<StoredEnvironment>,
    available_shells: Vec<ShellOption>,
}

impl EnvironmentService {
    /// Opens `environment.json` in `data_dir`; a missing file holds an empty environment.
    /// `available_shells` are the shells of the host, the preferred one first.
    ///
    /// # Errors
    ///
    /// [`EnvironmentError::Store`] naming the file when it cannot be read or parsed; the file
    /// is left as it was.
    pub fn open(
        data_dir: &Path,
        available_shells: Vec<ShellOption>,
    ) -> Result<Self, EnvironmentError> {
        Ok(Self {
            settings: JsonFile::open(data_dir.join("environment.json"))?,
            available_shells,
        })
    }

    /// Reads the environment. A stored shell that is no longer available reads as none.
    pub async fn get(&self) -> Environment {
        self.settings.read(|stored| self.environment(stored)).await
    }

    /// Validates and stores all settings of the environment, and returns it as stored: with a
    /// trimmed shell, directories, and variable names, and values as given.
    ///
    /// # Errors
    ///
    /// [`EnvironmentError::Invalid`] listing every rule the settings broke, and
    /// [`EnvironmentError::Store`] when `environment.json` cannot be written.
    pub async fn update(
        &self,
        request: &UpdateEnvironmentRequest,
    ) -> Result<Environment, EnvironmentError> {
        let mut violations = Vec::new();
        let next = StoredEnvironment {
            shell: valid_shell(
                request.shell.as_deref(),
                &self.available_shells,
                &mut violations,
            ),
            extra_path: valid_extra_path(&request.extra_path, &mut violations),
            variables: valid_variables(&request.variables, &mut violations),
        };
        if !violations.is_empty() {
            return Err(EnvironmentError::Invalid(violations));
        }
        self.settings
            .update(|stored| {
                *stored = next;
                Ok(self.environment(stored))
            })
            .await
    }

    fn environment(&self, stored: &StoredEnvironment) -> Environment {
        let chosen = self
            .available_shells
            .iter()
            .find(|shell| Some(&shell.id) == stored.shell.as_ref());
        let resolved = chosen.or(self.available_shells.first());
        Environment {
            shell: chosen.map(|shell| shell.id.clone()),
            resolved_shell: resolved.map_or_default(|shell| shell.id.clone()),
            available_shells: self.available_shells.clone(),
            extra_path: stored.extra_path.clone(),
            variables: stored.variables.clone(),
        }
    }
}
