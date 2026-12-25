use std::path::Path;

use lemma_core::wire::{Environment, ShellOption, UpdateEnvironmentRequest};
use lemma_fs::JsonFile;

use crate::environment_error::EnvironmentError;
use crate::environment_rules::{valid_extra_path, valid_shell, valid_variables};
use crate::host_shell::HostShell;
use crate::stored_environment::StoredEnvironment;

/// Execution environment service over `environment.json`.
#[derive(Debug)]
pub struct EnvironmentService {
    settings: JsonFile<StoredEnvironment>,
    available_shells: Vec<ShellOption>,
}

impl EnvironmentService {
    /// Opens `environment.json` in `data_dir`; a missing file holds an empty environment. The
    /// available shells are those installed on the host, the preferred one first.
    ///
    /// # Errors
    ///
    /// [`EnvironmentError::Store`] naming the file when it cannot be read or parsed; the file
    /// is left as it was.
    pub fn open(data_dir: &Path) -> Result<Self, EnvironmentError> {
        let installed = HostShell::installed().iter();
        let available_shells = installed
            .map(|shell| ShellOption {
                id: shell.id().to_owned(),
                label: shell.label().to_owned(),
            })
            .collect();
        Self::with_shells(data_dir, available_shells)
    }

    fn with_shells(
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

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::path::PathBuf;
    use std::{env, fs, io};

    use lemma_core::wire::{EnvVar, Environment, ShellOption, UpdateEnvironmentRequest};
    use lemma_core::{Field, FieldRule, FieldViolation};
    use uuid::Uuid;

    use super::{EnvironmentError, EnvironmentService};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> io::Result<Self> {
            let dir = env::temp_dir().join(format!("lemma-environment-{}", Uuid::new_v4()));
            fs::create_dir_all(&dir)?;
            Ok(Self(dir))
        }

        fn file(&self) -> PathBuf {
            self.0.join("environment.json")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn variable(key: &str, value: &str) -> EnvVar {
        EnvVar {
            key: key.to_owned(),
            value: value.to_owned(),
        }
    }

    fn shells(ids: &[&str]) -> Vec<ShellOption> {
        ids.iter()
            .map(|&id| ShellOption {
                id: id.to_owned(),
                label: id.to_uppercase(),
            })
            .collect()
    }

    /// The environment before any update on a host with `bash` and `sh`.
    fn empty() -> Environment {
        Environment {
            shell: None,
            resolved_shell: "bash".to_owned(),
            available_shells: shells(&["bash", "sh"]),
            extra_path: Vec::new(),
            variables: Vec::new(),
        }
    }

    fn request(
        shell: Option<&str>,
        extra_path: &[&str],
        variables: &[EnvVar],
    ) -> UpdateEnvironmentRequest {
        UpdateEnvironmentRequest {
            shell: shell.map(str::to_owned),
            extra_path: paths(extra_path),
            variables: variables.to_vec(),
        }
    }

    fn paths(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|&path| path.to_owned()).collect()
    }

    #[tokio::test]
    async fn an_update_is_normalized_and_survives_a_restart() -> Result<(), Box<dyn Error>> {
        let data = TempDir::new()?;
        let service = EnvironmentService::with_shells(&data.0, shells(&["bash", "sh"]))?;
        assert_eq!(service.get().await, empty());
        assert!(!data.file().exists(), "opening creates no file");

        let updated = service
            .update(&request(
                Some(" sh "),
                &[" /opt/b ", "/opt/a"],
                &[
                    variable(" http_proxy ", " spaced \n"),
                    variable("HTTP_PROXY", ""),
                    variable("_X1", "1"),
                ],
            ))
            .await?;

        let expected = Environment {
            shell: Some("sh".to_owned()),
            resolved_shell: "sh".to_owned(),
            extra_path: paths(&["/opt/b", "/opt/a"]),
            variables: vec![
                variable("http_proxy", " spaced \n"),
                variable("HTTP_PROXY", ""),
                variable("_X1", "1"),
            ],
            ..empty()
        };
        assert_eq!(updated, expected);
        assert_eq!(service.get().await, expected);
        let reopened = EnvironmentService::with_shells(&data.0, shells(&["bash", "sh"]))?;
        assert_eq!(reopened.get().await, expected, "after a restart");

        reopened.update(&request(Some("  "), &[], &[])).await?;
        assert_eq!(reopened.get().await, empty(), "cleared");
        Ok(())
    }

    #[tokio::test]
    async fn every_broken_row_is_reported_in_form_order_and_nothing_is_stored()
    -> Result<(), Box<dyn Error>> {
        let data = TempDir::new()?;
        let service = EnvironmentService::with_shells(&data.0, shells(&["bash", "sh"]))?;
        let separator = if cfg!(windows) { "/a\"b" } else { "/a:/b" };

        let updated = service
            .update(&request(
                Some("cmd"),
                &["/ok", "  ", "/a\0b", "/a\nb", "/a\rb", separator, " /ok "],
                &[
                    variable("FOO", "1"),
                    variable(" ", "2"),
                    variable("1A", "3"),
                    variable("A-B", "4"),
                    variable("É", "5"),
                    variable(" FOO ", "a\0b"),
                    variable("foo", "a\0b"),
                ],
            ))
            .await;

        let path = |index| Field::EnvironmentPath { index };
        let key = |index| Field::EnvironmentVariableKey { index };
        let value = |index| Field::EnvironmentVariableValue { index };
        let expected: Vec<_> = [
            (Field::EnvironmentShell, FieldRule::Malformed),
            (path(1), FieldRule::Required),
            (path(2), FieldRule::Malformed),
            (path(3), FieldRule::Malformed),
            (path(4), FieldRule::Malformed),
            (path(5), FieldRule::Malformed),
            (path(6), FieldRule::Taken),
            (key(1), FieldRule::Required),
            (key(2), FieldRule::Malformed),
            (key(3), FieldRule::Malformed),
            (key(4), FieldRule::Malformed),
            (key(5), FieldRule::Taken),
            (value(5), FieldRule::Malformed),
            (value(6), FieldRule::Malformed),
        ]
        .into_iter()
        .map(|(field, rule)| FieldViolation::new(field, rule))
        .collect();
        match updated {
            Err(EnvironmentError::Invalid(violations)) => assert_eq!(violations, expected),
            other => panic!("not rejected: {other:?}"),
        }
        assert_eq!(service.get().await, empty());
        assert!(!data.file().exists(), "nothing is written");
        Ok(())
    }

    #[tokio::test]
    async fn a_stored_shell_that_was_removed_reads_as_none() -> Result<(), Box<dyn Error>> {
        let data = TempDir::new()?;
        fs::write(data.file(), r#"{"extra_path":[],"variables":[]}"#)?;
        let service = EnvironmentService::with_shells(&data.0, shells(&["bash", "sh"]))?;
        assert_eq!(service.get().await, empty(), "a file without a shell");
        service.update(&request(Some("bash"), &[], &[])).await?;

        let without_bash = EnvironmentService::with_shells(&data.0, shells(&["zsh", "sh"]))?;
        let read = without_bash.get().await;

        assert_eq!((read.shell, read.resolved_shell), (None, "zsh".to_owned()));
        Ok(())
    }

    #[tokio::test]
    async fn a_failed_write_keeps_the_stored_environment() -> Result<(), Box<dyn Error>> {
        let data = TempDir::new()?;
        let service = EnvironmentService::with_shells(&data.0, shells(&["bash", "sh"]))?;
        let stored = service
            .update(&request(None, &[], &[variable("FOO", "1")]))
            .await?;
        fs::create_dir(data.0.join("environment.json.tmp"))?;

        let failed = service
            .update(&request(None, &[], &[variable("FOO", "2")]))
            .await;

        assert!(
            matches!(&failed, Err(EnvironmentError::Store(detail)) if detail.contains("environment.json")),
            "{failed:?}"
        );
        assert_eq!(service.get().await, stored);
        let reopened = EnvironmentService::with_shells(&data.0, shells(&["bash", "sh"]))?;
        assert_eq!(reopened.get().await, stored);
        Ok(())
    }

    #[test]
    fn a_corrupt_file_fails_to_open_and_is_kept() -> Result<(), Box<dyn Error>> {
        let data = TempDir::new()?;
        fs::write(data.file(), "{ not json")?;

        let opened = EnvironmentService::with_shells(&data.0, shells(&["bash", "sh"]));

        let path = data.file().display().to_string();
        assert!(
            matches!(&opened, Err(EnvironmentError::Store(detail)) if detail.contains(&path)),
            "{opened:?}"
        );
        assert_eq!(fs::read_to_string(data.file())?, "{ not json");
        Ok(())
    }
}
