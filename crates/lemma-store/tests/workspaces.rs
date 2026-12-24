//! Named workspaces in a temporary data directory: naming, listing, binding, and deletion.

use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::TimeDelta;
use lemma_core::FieldRule;
use lemma_store::session::{Session, SessionError, SessionService};
use uuid::Uuid;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> io::Result<Self> {
        let dir = env::temp_dir().join(format!("lemma-workspaces-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

async fn names(sessions: &SessionService) -> Result<Vec<String>, SessionError> {
    let workspaces = sessions.list_workspaces().await?;
    Ok(workspaces.into_iter().map(|entry| entry.name).collect())
}

/// Links `link` to the directory `target`; on Windows a junction, which needs no privilege.
#[cfg(unix)]
fn link_dir(target: &Path, link: &Path) -> io::Result<()> {
    use std::os::unix::fs::symlink;

    symlink(target, link)
}

#[cfg(windows)]
fn link_dir(target: &Path, link: &Path) -> io::Result<()> {
    use std::process::{Command, Stdio};

    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdout(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("mklink /J exited with {status}")))
    }
}

#[tokio::test]
async fn created_workspaces_are_listed_by_name_regardless_of_case() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    assert!(sessions.list_workspaces().await?.is_empty(), "none yet");
    assert!(
        !sessions.workspaces_dir().exists(),
        "listing creates nothing"
    );

    let created = sessions.create_workspace("  项目 资料 ").await?;
    for name in ["beta", "Alpha", "v1.2_x-y"] {
        sessions.create_workspace(name).await?;
    }
    fs::write(sessions.workspaces_dir().join("file.txt"), "x")?;

    let dir = dunce::canonicalize(&data.0)?.join("workspaces");
    assert_eq!(sessions.workspaces_dir(), dir);
    assert_eq!(created.name, "项目 资料");
    assert_eq!(Path::new(&created.path), dir.join("项目 资料"));
    assert!(Path::new(&created.path).is_dir(), "created on disk");
    assert_eq!(
        names(&sessions).await?,
        ["Alpha", "beta", "v1.2_x-y", "项目 资料"]
    );
    assert!(
        sessions.list_workspaces().await?.contains(&created),
        "listed as created"
    );
    Ok(())
}

#[tokio::test]
async fn a_name_that_is_invalid_or_taken_creates_nothing() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    sessions.create_workspace("notes").await?;
    let too_long = "字".repeat(65);

    for (name, rule) in [
        ("  ", FieldRule::Required),
        (&too_long, FieldRule::OutOfRange),
        ("../notes", FieldRule::Malformed),
        ("con.txt", FieldRule::Malformed),
        (" notes ", FieldRule::Taken),
    ] {
        let created = sessions.create_workspace(name).await;
        assert!(
            matches!(created, Err(SessionError::InvalidWorkspaceName(broken)) if broken == rule),
            "{name:?}: {created:?}"
        );
    }
    assert_eq!(names(&sessions).await?, ["notes"]);
    Ok(())
}

#[tokio::test]
async fn an_unusable_workspaces_path_is_a_store_error() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    fs::write(sessions.workspaces_dir(), "not a directory")?;

    let listed = sessions.list_workspaces().await;
    let created = sessions.create_workspace("notes").await;

    assert!(matches!(listed, Err(SessionError::Store(_))), "{listed:?}");
    assert!(
        matches!(created, Err(SessionError::Store(_))),
        "{created:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_workspace_is_deleted_only_while_no_session_is_bound_to_it() -> Result<(), Box<dyn Error>>
{
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let workspace = sessions.create_workspace("notes").await?;
    let sibling = sessions.create_workspace("notes-2").await?;
    let nested = Path::new(&workspace.path).join("nested");
    fs::create_dir(&nested)?;
    fs::write(nested.join("a.txt"), "x")?;
    sessions.create(&[&sibling.path]).await?;

    for bound in [Path::new(&workspace.path), &nested] {
        let session = sessions.create(&[bound]).await?;
        assert_eq!(session.directories, [bound.display().to_string()]);
        let refused = sessions.delete_workspace("notes").await;
        assert!(
            matches!(refused, Err(SessionError::WorkspaceInUse)),
            "{bound:?}: {refused:?}"
        );
        assert!(nested.join("a.txt").exists(), "nothing is deleted");
        sessions.record_append(&Session {
            directories: Vec::new(),
            updated_at: session.updated_at + TimeDelta::seconds(1),
            ..session
        });
    }
    sessions.delete_workspace(" notes ").await?;

    assert_eq!(names(&sessions).await?, ["notes-2"]);
    let again = sessions.delete_workspace("notes").await;
    assert!(
        matches!(again, Err(SessionError::WorkspaceNotFound)),
        "{again:?}"
    );
    Ok(())
}

#[tokio::test]
async fn deleting_a_session_keeps_the_workspace_it_was_bound_to() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let workspace = sessions.create_workspace("notes").await?;
    let file = Path::new(&workspace.path).join("a.txt");
    fs::write(&file, "kept")?;
    let session = sessions.create(&[&workspace.path]).await?;

    sessions.delete(session.id).await?;

    assert_eq!(fs::read_to_string(&file)?, "kept");
    sessions.delete_workspace("notes").await?;
    assert!(!file.exists(), "free after its session is gone");
    Ok(())
}

#[tokio::test]
async fn only_directories_inside_workspaces_can_be_deleted() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let outside = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    sessions.create_workspace("notes").await?;
    let protected = data.0.join("logs");
    fs::create_dir(&protected)?;
    fs::write(sessions.workspaces_dir().join("file"), "x")?;
    link_dir(&outside.0, &sessions.workspaces_dir().join("outside"))?;
    link_dir(&protected, &sessions.workspaces_dir().join("logs"))?;

    assert_eq!(names(&sessions).await?, ["notes"], "links are left out");
    for name in ["", "..", "../logs", "missing", "file", "outside", "logs"] {
        let deleted = sessions.delete_workspace(name).await;
        assert!(
            matches!(deleted, Err(SessionError::WorkspaceNotFound)),
            "{name:?}: {deleted:?}"
        );
    }
    assert!(outside.0.is_dir() && protected.is_dir(), "targets are kept");

    let bound = sessions
        .create(&[sessions.workspaces_dir().join("logs")])
        .await;
    assert!(
        matches!(bound, Err(SessionError::DataDirForbidden(_))),
        "a link into a protected directory: {bound:?}"
    );
    Ok(())
}
