//! Directories sessions can be bound to, normalized against a temporary data directory.

use std::error::Error;
#[cfg(any(windows, target_os = "linux"))]
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, fs};

use lemma_workspace::{WorkspaceError, WorkspaceService};
use uuid::Uuid;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Result<Self, Box<dyn Error>> {
        let dir = env::temp_dir().join(format!("lemma-directories-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn directories_are_normalized_to_canonical_paths_sorted_and_without_duplicates()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let parent = TempDir::new()?;
    let (first, second) = (parent.0.join("a"), parent.0.join("b"));
    fs::create_dir(&first)?;
    fs::create_dir(&second)?;
    let canonical = dunce::canonicalize(&parent.0)?;
    let spelled = second.join("..").join("a");
    let workspaces = WorkspaceService::open(&data.0).await?;

    let bound = workspaces
        .normalize_directories(&[&second, &spelled, &first])
        .await?;

    let bound: Vec<&Path> = bound.iter().map(Path::new).collect();
    assert_eq!(bound, [canonical.join("a"), canonical.join("b")]);
    let none: [&Path; 0] = [];
    assert!(workspaces.normalize_directories(&none).await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn the_data_directory_and_its_protected_paths_cannot_be_bound() -> Result<(), Box<dyn Error>>
{
    let home = TempDir::new()?;
    let data = home.0.join("data");
    let sibling = home.0.join("data-sibling");
    fs::create_dir(&sibling)?;
    let workspaces = WorkspaceService::open(&data).await?;
    let named = data.join("workspaces");
    let logs = data.join("logs");
    let scratch = workspaces.scratch_path(Uuid::new_v4());
    for dir in [&named, &logs, &scratch] {
        fs::create_dir_all(dir)?;
    }
    let spelled = sibling.join("..").join("data");
    let escaping = named.join("..").join("logs");

    for path in [&data, &named, &logs, &scratch, &spelled, &escaping] {
        let bound = workspaces.normalize_directories(&[&sibling, path]).await;
        assert!(
            matches!(&bound, Err(WorkspaceError::DataDirForbidden(named)) if *named == path.display().to_string()),
            "{path:?}: {bound:?}"
        );
    }
    assert_eq!(workspaces.data_dir(), dunce::canonicalize(&data)?);

    let allowed = workspaces
        .normalize_directories(&[&sibling, &home.0])
        .await?;
    assert_eq!(allowed.len(), 2, "an ancestor and a sibling: {allowed:?}");
    Ok(())
}

#[tokio::test]
async fn a_directory_must_be_an_absolute_path_to_an_existing_directory()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let file = data.0.join("not-a-dir");
    fs::write(&file, "x")?;
    let missing = data.0.join("missing");
    let workspaces = WorkspaceService::open(&data.0).await?;

    for path in [Path::new("relative"), missing.as_path(), file.as_path()] {
        let bound = workspaces.normalize_directories(&[path]).await;
        assert!(
            matches!(bound, Err(WorkspaceError::DirectoryNotFound(_))),
            "{path:?}: {bound:?}"
        );
    }
    Ok(())
}

#[cfg(any(windows, target_os = "linux"))]
#[tokio::test]
async fn a_directory_whose_path_is_not_unicode_is_not_found() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let parent = TempDir::new()?;
    let dir = parent.0.join(non_unicode_name());
    fs::create_dir(&dir)?;
    let workspaces = WorkspaceService::open(&data.0).await?;

    let bound = workspaces.normalize_directories(&[&dir]).await;

    assert!(
        matches!(bound, Err(WorkspaceError::DirectoryNotFound(_))),
        "{bound:?}"
    );
    Ok(())
}

#[cfg(windows)]
fn non_unicode_name() -> OsString {
    use std::os::windows::ffi::OsStringExt;

    OsString::from_wide(&[0xd800])
}

#[cfg(target_os = "linux")]
fn non_unicode_name() -> OsString {
    use std::os::unix::ffi::OsStringExt;

    OsString::from_vec(vec![0xff])
}
