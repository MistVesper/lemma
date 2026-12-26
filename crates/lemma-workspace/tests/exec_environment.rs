//! The environment of commands that `LocalExecEnv` runs in a real shell.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs, io};

use lemma_workspace::{CancelToken, ExecEnv, ExecEnvironment, ExecError, HostShell, LocalExecEnv};
use uuid::Uuid;

struct Workspace(PathBuf);

impl Workspace {
    fn new() -> Result<Self, Box<dyn Error>> {
        let root = env::temp_dir().join(format!("lemma-command-env-{}", Uuid::new_v4()));
        fs::create_dir_all(&root)?;
        Ok(Self(dunce::canonicalize(root)?))
    }

    async fn env(&self, environment: ExecEnvironment) -> io::Result<LocalExecEnv> {
        LocalExecEnv::open(&[&self.0], None, environment, CancelToken::new()).await
    }

    /// The value of the variable `name` in a command run with `environment`.
    async fn variable(
        &self,
        environment: ExecEnvironment,
        name: &str,
    ) -> Result<String, Box<dyn Error>> {
        let print = if cfg!(windows) {
            format!("echo %{name}%")
        } else {
            format!("printf '%s' \"${name}\"")
        };
        self.output(environment, &print).await
    }

    async fn output(
        &self,
        environment: ExecEnvironment,
        command: &str,
    ) -> Result<String, Box<dyn Error>> {
        let env = self.env(environment).await?;
        let ran = env
            .exec_command(command, None, Duration::from_secs(30), &|_| {})
            .await?;
        assert_eq!(ran.exit_code, Some(0), "{ran:?}");
        Ok(ran.stdout.trim_end().to_owned())
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn variables(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|&(key, value)| (key.to_owned(), value.to_owned()))
        .collect()
}

#[tokio::test]
async fn variables_are_set_and_replace_those_of_the_host() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let environment = ExecEnvironment {
        variables: variables(&[
            ("LEMMA_TEST_FOO", "bar baz"),
            ("CARGO_MANIFEST_DIR", "mine"),
        ]),
        ..ExecEnvironment::default()
    };

    let set = workspace
        .variable(environment.clone(), "LEMMA_TEST_FOO")
        .await?;
    let replaced = workspace
        .variable(environment, "CARGO_MANIFEST_DIR")
        .await?;

    assert!(env::var_os("CARGO_MANIFEST_DIR").is_some(), "set by cargo");
    assert_eq!(set, "bar baz");
    assert_eq!(replaced, "mine");
    Ok(())
}

#[tokio::test]
async fn extra_directories_come_before_the_path_of_the_host() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let extra = [workspace.0.join("first"), workspace.0.join("second")];
    let host = env::var_os("PATH").ok_or("no PATH")?;

    let inherited = workspace
        .variable(ExecEnvironment::default(), "PATH")
        .await?;
    let extended = ExecEnvironment {
        extra_path: extra.to_vec(),
        ..ExecEnvironment::default()
    };
    let extended = workspace.variable(extended, "PATH").await?;

    assert_eq!(inherited, host.to_string_lossy(), "unchanged by default");
    let extended: Vec<_> = env::split_paths(&extended).collect();
    let expected: Vec<_> = extra.into_iter().chain(env::split_paths(&host)).collect();
    assert_eq!(extended, expected);
    Ok(())
}

#[tokio::test]
async fn a_program_in_an_extra_directory_runs_by_name() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let bin = workspace.0.join("bin");
    fs::create_dir(&bin)?;
    install_program(&bin.join("lemma-test-tool"))?;
    let environment = ExecEnvironment {
        extra_path: vec![bin],
        ..ExecEnvironment::default()
    };

    let output = workspace.output(environment, "lemma-test-tool").await?;

    assert_eq!(output, "found");
    Ok(())
}

#[cfg(windows)]
fn install_program(path: &Path) -> io::Result<()> {
    fs::write(path.with_extension("cmd"), "@echo found\r\n")
}

#[cfg(unix)]
fn install_program(path: &Path) -> io::Result<()> {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    fs::write(path, "#!/bin/sh\necho found\n")?;
    fs::set_permissions(path, Permissions::from_mode(0o755))
}

#[tokio::test]
async fn a_configured_path_replaces_the_one_of_the_host() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let extra = workspace.0.join("extra");
    let own = system_directory();
    let mut names = vec!["PATH"];
    if cfg!(windows) {
        names.push("Path");
    }

    for name in names {
        let replacing = ExecEnvironment {
            variables: variables(&[(name, own)]),
            ..ExecEnvironment::default()
        };
        let extended = ExecEnvironment {
            extra_path: vec![extra.clone()],
            ..replacing.clone()
        };

        assert_eq!(workspace.variable(replacing, "PATH").await?, own, "{name}");
        let extended = workspace.variable(extended, "PATH").await?;
        let extended: Vec<_> = env::split_paths(&extended).collect();
        assert_eq!(extended, [extra.clone(), PathBuf::from(own)], "{name}");
    }
    Ok(())
}

/// A directory that holds the shell.
fn system_directory() -> &'static str {
    if cfg!(windows) {
        r"C:\Windows\System32"
    } else {
        "/bin"
    }
}

#[tokio::test]
async fn fallbacks_set_home_and_create_tmpdir() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let home = workspace.0.join("home");
    let tmpdir = workspace.0.join("nested").join("tmp");
    let environment = ExecEnvironment {
        fallback_home: Some(home.clone()),
        fallback_tmpdir: Some(tmpdir.clone()),
        ..ExecEnvironment::default()
    };

    let found_home = workspace.variable(environment.clone(), "HOME").await?;
    assert!(tmpdir.is_dir(), "created before the command runs");
    let found_tmpdir = workspace.variable(environment, "TMPDIR").await?;

    assert_eq!(PathBuf::from(found_home), home);
    assert_eq!(PathBuf::from(found_tmpdir), tmpdir);
    Ok(())
}

#[tokio::test]
async fn configured_variables_win_over_the_fallbacks() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let tmpdir = workspace.0.join("tmp");
    let environment = ExecEnvironment {
        variables: variables(&[("HOME", "/my/home"), ("TMPDIR", "/my/tmp")]),
        fallback_home: Some(workspace.0.clone()),
        fallback_tmpdir: Some(tmpdir.clone()),
        ..ExecEnvironment::default()
    };

    let home = workspace.variable(environment.clone(), "HOME").await?;
    let found_tmpdir = workspace.variable(environment, "TMPDIR").await?;

    assert_eq!(home, "/my/home");
    assert_eq!(found_tmpdir, "/my/tmp");
    assert!(!tmpdir.exists(), "an unused fallback is not created");
    Ok(())
}

#[tokio::test]
async fn an_environment_that_cannot_be_built_fails_the_command() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let file = workspace.0.join("file");
    fs::write(&file, "x")?;
    let unjoinable = if cfg!(windows) { "a\"b" } else { "a:b" };

    for (environment, detail) in [
        (
            ExecEnvironment {
                fallback_tmpdir: Some(file.join("tmp")),
                ..ExecEnvironment::default()
            },
            "create TMPDIR ",
        ),
        (
            ExecEnvironment {
                extra_path: vec![PathBuf::from(unjoinable)],
                ..ExecEnvironment::default()
            },
            "compose PATH: ",
        ),
    ] {
        let env = workspace.env(environment).await?;
        let ran = env
            .exec_command("echo x", None, Duration::from_secs(30), &|_| {})
            .await;
        assert!(
            matches!(&ran, Err(ExecError::Execution(message)) if message.starts_with(detail)),
            "{detail}: {ran:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn every_installed_shell_runs_commands_and_reports_their_exit_code()
-> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let installed = HostShell::installed();
    assert_eq!(installed.last(), Some(&HostShell::default()));

    for shell in installed {
        assert_eq!(&HostShell::resolve(shell.id()), shell);
        let env = workspace
            .env(ExecEnvironment {
                shell: shell.clone(),
                variables: variables(&[("LEMMA_TEST_FOO", "bar")]),
                ..ExecEnvironment::default()
            })
            .await?;
        assert_eq!(env.shell(), shell);
        let print = match shell.id() {
            "cmd" => "echo %LEMMA_TEST_FOO%& exit 3",
            "pwsh" | "powershell" => "echo $env:LEMMA_TEST_FOO; exit 3",
            _ => "echo \"$LEMMA_TEST_FOO\"; exit 3",
        };
        let ran = env
            .exec_command(print, None, Duration::from_secs(60), &|_| {})
            .await?;
        assert_eq!(
            (ran.stdout.trim_end(), ran.exit_code),
            ("bar", Some(3)),
            "{shell:?}: {ran:?}"
        );
    }
    assert_eq!(HostShell::resolve("missing"), HostShell::default());
    Ok(())
}

#[cfg(windows)]
async fn assert_powershell_cases(cases: &[(&str, i32, &str)]) -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let shells = HostShell::installed()
        .iter()
        .filter(|shell| matches!(shell.id(), "pwsh" | "powershell"));

    for shell in shells {
        let env = workspace
            .env(ExecEnvironment {
                shell: shell.clone(),
                variables: variables(&[("NO_COLOR", "1")]),
                ..ExecEnvironment::default()
            })
            .await?;
        for &(command, exit_code, stdout) in cases {
            let ran = env
                .exec_command(command, None, Duration::from_secs(60), &|_| {})
                .await?;
            assert_eq!(
                (ran.exit_code, ran.stdout.trim()),
                (Some(exit_code), stdout),
                "{} {command}: {ran:?}",
                shell.id()
            );
        }
    }
    Ok(())
}

#[cfg(windows)]
#[tokio::test]
async fn powershell_keeps_exit_codes() -> Result<(), Box<dyn Error>> {
    assert_powershell_cases(&[
        ("cmd /c exit 7", 7, ""),
        ("Get-Item missing", 1, ""),
        ("cmd /c exit 0; Get-Item missing", 1, ""),
        ("cmd /c exit 7; Write-Output ok", 0, "ok"),
    ])
    .await
}

#[cfg(windows)]
#[tokio::test]
async fn powershell_keeps_table_and_block_output() -> Result<(), Box<dyn Error>> {
    assert_powershell_cases(&[
        ("Write-Output 'a \"b\"' # note", 0, "a \"b\""),
        ("begin { 'x' } end { 'y' }", 0, "x\r\ny"),
        ("[pscustomobject]@{ a = 5 }", 0, "a\r\n-\r\n5"),
        (
            "[pscustomobject]@{ a = 5 }; cmd /c exit 7",
            7,
            "a\r\n-\r\n5",
        ),
    ])
    .await
}

#[cfg(windows)]
#[tokio::test]
async fn cmd_takes_quotes_as_they_are() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    fs::create_dir(workspace.0.join("a b"))?;
    fs::write(workspace.0.join(r"a b\say.cmd"), "@echo %~1")?;

    for (command, stdout) in [
        (r#"echo "a b""#, r#""a b""#),
        (r#""a b\say.cmd" "c d""#, "c d"),
        (r#"echo "a"& echo b"#, "\"a\"\r\nb"),
    ] {
        let environment = ExecEnvironment {
            shell: HostShell::resolve("cmd"),
            ..ExecEnvironment::default()
        };
        assert_eq!(workspace.output(environment, command).await?, stdout);
    }
    Ok(())
}
