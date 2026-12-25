use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, io};

use lemma_core::wire::Environment;
use tokio::fs;

use crate::exec_environment::ExecEnvironment;
use crate::host_shell::HostShell;
use crate::workspace_service::WorkspaceService;

const HOME_VARIABLES: &[&str] = if cfg!(windows) {
    &["HOME", "USERPROFILE"]
} else {
    &["HOME"]
};
const TMPDIR_VARIABLES: &[&str] = if cfg!(windows) {
    &["TMPDIR", "TEMP", "TMP"]
} else {
    &["TMPDIR"]
};

/// The places that commands can already find on the host, which Android names none of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostPlaces {
    has_home: bool,
    has_tmpdir: bool,
}

impl HostPlaces {
    /// Reads the variables of the engine process and looks for `/tmp`.
    #[must_use]
    pub fn detect() -> Self {
        Self::find(|name| env::var_os(name), Path::new("/tmp").is_dir())
    }

    fn find(variable: impl Fn(&str) -> Option<OsString>, has_shared_tmpdir: bool) -> Self {
        let names_one = |names: &[&str]| {
            names
                .iter()
                .any(|name| variable(name).is_some_and(|value| !value.is_empty()))
        };
        Self {
            has_home: names_one(HOME_VARIABLES),
            has_tmpdir: names_one(TMPDIR_VARIABLES) || has_shared_tmpdir,
        }
    }
}

/// The shell and environment of commands that run in `roots`: those the user configured, with a
/// home and a temporary directory where `host` has none.
///
/// # Errors
///
/// The [`io::Error`] when the home of a session with several roots cannot be created.
pub async fn command_environment(
    configured: Environment,
    roots: &[PathBuf],
    workspaces: &WorkspaceService,
    host: HostPlaces,
) -> io::Result<ExecEnvironment> {
    let fallback_home = match roots {
        _ if host.has_home => None,
        [root] => Some(root.clone()),
        _ => {
            let home = workspaces.workspaces_dir().to_path_buf();
            fs::create_dir_all(&home).await?;
            Some(home)
        }
    };
    let variables = configured.variables.into_iter();
    Ok(ExecEnvironment {
        shell: HostShell::resolve(&configured.resolved_shell),
        extra_path: configured
            .extra_path
            .into_iter()
            .map(PathBuf::from)
            .collect(),
        variables: variables
            .map(|variable| (variable.key, variable.value))
            .collect(),
        fallback_home,
        fallback_tmpdir: (!host.has_tmpdir).then(|| workspaces.data_dir().join("tmp")),
    })
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fs;

    use lemma_core::wire::EnvVar;
    use uuid::Uuid;

    use super::*;

    const BARE: HostPlaces = HostPlaces {
        has_home: false,
        has_tmpdir: false,
    };
    const COMPLETE: HostPlaces = HostPlaces {
        has_home: true,
        has_tmpdir: true,
    };

    #[test]
    fn a_place_is_found_through_any_variable_with_a_value() {
        assert_eq!(HostPlaces::find(|_| None, false), BARE);
        assert_eq!(HostPlaces::find(|_| Some(OsString::new()), false), BARE);
        assert_eq!(HostPlaces::find(|_| Some("/x".into()), false), COMPLETE);
        assert!(HostPlaces::find(|_| None, true).has_tmpdir, "/tmp exists");
        for (places, names) in [
            (HOME_VARIABLES, "has_home"),
            (TMPDIR_VARIABLES, "has_tmpdir"),
        ] {
            for place in places {
                let found = HostPlaces::find(|name| (name == *place).then(|| "/x".into()), false);
                let expected = HostPlaces {
                    has_home: names == "has_home",
                    has_tmpdir: names == "has_tmpdir",
                };
                assert_eq!(found, expected, "{place}");
            }
        }
    }

    #[tokio::test]
    async fn only_a_host_without_a_home_or_tmpdir_gets_fallbacks() -> Result<(), Box<dyn Error>> {
        let data = env::temp_dir().join(format!("lemma-command-env-{}", Uuid::new_v4()));
        let workspaces = WorkspaceService::open(&data).await?;
        let configured = Environment {
            resolved_shell: HostShell::default().id().to_owned(),
            extra_path: vec!["/opt/bin".to_owned()],
            variables: vec![EnvVar {
                key: "FOO".to_owned(),
                value: "bar".to_owned(),
            }],
            ..Environment::default()
        };
        let (one, two) = ([PathBuf::from("/a")], ["/a", "/b"].map(PathBuf::from));

        let complete = command_environment(configured.clone(), &two, &workspaces, COMPLETE).await?;
        assert!(!workspaces.workspaces_dir().exists(), "nothing is created");
        let single = command_environment(configured.clone(), &one, &workspaces, BARE).await?;
        let several = command_environment(configured, &two, &workspaces, BARE).await?;
        let home_exists = workspaces.workspaces_dir().is_dir();
        fs::remove_dir_all(&data)?;

        let expected = ExecEnvironment {
            shell: HostShell::default(),
            extra_path: vec![PathBuf::from("/opt/bin")],
            variables: vec![("FOO".to_owned(), "bar".to_owned())],
            fallback_home: None,
            fallback_tmpdir: None,
        };
        assert_eq!(complete, expected);
        let fallback_tmpdir = Some(workspaces.data_dir().join("tmp"));
        assert_eq!(
            single,
            ExecEnvironment {
                fallback_home: Some(PathBuf::from("/a")),
                fallback_tmpdir: fallback_tmpdir.clone(),
                ..expected.clone()
            }
        );
        assert_eq!(
            several,
            ExecEnvironment {
                fallback_home: Some(workspaces.workspaces_dir().to_path_buf()),
                fallback_tmpdir,
                ..expected
            }
        );
        assert!(home_exists, "the home of several roots is created");
        Ok(())
    }
}
