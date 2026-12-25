//! Named workspaces in a temporary data directory: naming, listing, and deletion.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use lemma_core::FieldRule;
use lemma_workspace::{WorkspaceError, WorkspaceService};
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

async fn names(workspaces: &WorkspaceService) -> Result<Vec<String>, WorkspaceError> {
    let listed = workspaces.list().await?;
    Ok(listed.into_iter().map(|entry| entry.name).collect())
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
    let workspaces = WorkspaceService::open(&data.0).await?;
    assert!(workspaces.list().await?.is_empty(), "none yet");
    assert!(
        !workspaces.workspaces_dir().exists(),
        "listing creates nothing"
    );

    let created = workspaces.create("  项目 资料 ").await?;
    for name in ["beta", "Alpha", "v1.2_x-y"] {
        workspaces.create(name).await?;
    }
    fs::write(workspaces.workspaces_dir().join("file.txt"), "x")?;

    let dir = dunce::canonicalize(&data.0)?.join("workspaces");
    assert_eq!(workspaces.workspaces_dir(), dir);
    assert_eq!(created.name, "项目 资料");
    assert_eq!(Path::new(&created.path), dir.join("项目 资料"));
    assert!(Path::new(&created.path).is_dir(), "created on disk");
    assert_eq!(
        names(&workspaces).await?,
        ["Alpha", "beta", "v1.2_x-y", "项目 资料"]
    );
    assert!(
        workspaces.list().await?.contains(&created),
        "listed as created"
    );
    Ok(())
}

#[tokio::test]
async fn a_name_that_is_invalid_or_taken_creates_nothing() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let workspaces = WorkspaceService::open(&data.0).await?;
    workspaces.create("notes").await?;
    let too_long = "字".repeat(65);

    for (name, rule) in [
        ("  ", FieldRule::Required),
        (&too_long, FieldRule::OutOfRange),
        ("../notes", FieldRule::Malformed),
        ("con.txt", FieldRule::Malformed),
        (" notes ", FieldRule::Taken),
    ] {
        let created = workspaces.create(name).await;
        assert!(
            matches!(created, Err(WorkspaceError::InvalidName(broken)) if broken == rule),
            "{name:?}: {created:?}"
        );
    }
    assert_eq!(names(&workspaces).await?, ["notes"]);
    Ok(())
}

#[tokio::test]
async fn an_unusable_workspaces_path_is_a_store_error() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let workspaces = WorkspaceService::open(&data.0).await?;
    fs::write(workspaces.workspaces_dir(), "not a directory")?;

    let listed = workspaces.list().await;
    let created = workspaces.create("notes").await;

    assert!(
        matches!(listed, Err(WorkspaceError::Store(_))),
        "{listed:?}"
    );
    assert!(
        matches!(created, Err(WorkspaceError::Store(_))),
        "{created:?}"
    );
    Ok(())
}

#[tokio::test]
async fn only_directories_inside_workspaces_can_be_deleted() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let outside = TempDir::new()?;
    let workspaces = WorkspaceService::open(&data.0).await?;
    workspaces.create("notes").await?;
    let protected = data.0.join("logs");
    fs::create_dir(&protected)?;
    fs::write(workspaces.workspaces_dir().join("file"), "x")?;
    link_dir(&outside.0, &workspaces.workspaces_dir().join("outside"))?;
    link_dir(&protected, &workspaces.workspaces_dir().join("logs"))?;

    assert_eq!(names(&workspaces).await?, ["notes"], "links are left out");
    for name in ["", "..", "../logs", "missing", "file", "outside", "logs"] {
        let deleted = workspaces.delete(name, |_| false).await;
        assert!(
            matches!(deleted, Err(WorkspaceError::NotFound)),
            "{name:?}: {deleted:?}"
        );
    }
    assert!(outside.0.is_dir() && protected.is_dir(), "targets are kept");

    let link = workspaces.workspaces_dir().join("logs");
    let bound = workspaces.normalize_directories(&[link]).await;
    assert!(
        matches!(bound, Err(WorkspaceError::DataDirForbidden(_))),
        "a link into a protected directory: {bound:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_workspace_is_deleted_only_while_nothing_is_bound_to_it() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let workspaces = WorkspaceService::open(&data.0).await?;
    let notes = workspaces.create("notes").await?;
    workspaces.create("notes-2").await?;
    let file = Path::new(&notes.path).join("a.txt");
    fs::write(&file, "x")?;

    let refused = workspaces
        .delete("notes", |directory| directory == Path::new(&notes.path))
        .await;
    assert!(matches!(refused, Err(WorkspaceError::InUse)), "{refused:?}");
    assert!(file.exists(), "nothing is deleted");

    workspaces.delete(" notes ", |_| false).await?;
    assert_eq!(names(&workspaces).await?, ["notes-2"]);
    let again = workspaces.delete("notes", |_| false).await;
    assert!(matches!(again, Err(WorkspaceError::NotFound)), "{again:?}");
    Ok(())
}

#[tokio::test]
async fn a_scratch_directory_is_deleted_with_its_content_or_when_missing()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let workspaces = WorkspaceService::open(&data.0).await?;
    let (id, blocked) = (Uuid::new_v4(), Uuid::new_v4());
    let scratch = workspaces.scratch_path(id);
    fs::create_dir_all(scratch.join("nested"))?;
    fs::write(scratch.join("nested").join("note.txt"), "x")?;
    fs::write(workspaces.scratch_path(blocked), "not a directory")?;

    workspaces.delete_scratch(id).await?;
    workspaces.delete_scratch(id).await?;

    assert!(!scratch.exists(), "deleted");
    assert!(workspaces.delete_scratch(blocked).await.is_err(), "a file");
    Ok(())
}
