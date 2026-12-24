use std::path::Path;

use lemma_core::wire::{EnvVar, Environment};

use crate::json_file::JsonFile;

use super::environment_error::EnvironmentError;
use super::environment_rules::{valid_extra_path, valid_variables};
use super::stored_environment::StoredEnvironment;

/// Execution environment service over `environment.json`.
#[derive(Debug)]
pub struct EnvironmentService {
    settings: JsonFile<StoredEnvironment>,
}

impl EnvironmentService {
    /// Opens `environment.json` in `data_dir`; a missing file holds an empty environment.
    ///
    /// # Errors
    ///
    /// [`EnvironmentError::Store`] naming the file when it cannot be read or parsed; the file
    /// is left as it was.
    pub fn open(data_dir: &Path) -> Result<Self, EnvironmentError> {
        Ok(Self {
            settings: JsonFile::open(data_dir.join("environment.json"))?,
        })
    }

    /// Reads the environment.
    pub async fn get(&self) -> Environment {
        self.settings
            .read(|stored| Environment {
                extra_path: stored.extra_path.clone(),
                variables: stored.variables.clone(),
            })
            .await
    }

    /// Validates and stores the whole environment, and returns it as stored: with trimmed
    /// directories and variable names, and values as given.
    ///
    /// # Errors
    ///
    /// [`EnvironmentError::Invalid`] listing every rule the rows broke, and
    /// [`EnvironmentError::Store`] when `environment.json` cannot be written.
    pub async fn update(
        &self,
        extra_path: &[String],
        variables: &[EnvVar],
    ) -> Result<Environment, EnvironmentError> {
        let mut violations = Vec::new();
        let extra_path = valid_extra_path(extra_path, &mut violations);
        let variables = valid_variables(variables, &mut violations);
        if !violations.is_empty() {
            return Err(EnvironmentError::Invalid(violations));
        }
        self.settings
            .update(|stored| {
                stored.extra_path.clone_from(&extra_path);
                stored.variables.clone_from(&variables);
                Ok(Environment {
                    extra_path,
                    variables,
                })
            })
            .await
    }
}
