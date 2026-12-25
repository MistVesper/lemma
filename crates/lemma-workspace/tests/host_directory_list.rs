//! Host directory listings of a real temporary workspace.

mod common;

use std::error::Error;
use std::path::Path;
use std::{env, fs, io};

use lemma_workspace::{HostDirectoryError, list_host_directories};

use crate::common::{Workspace, link_dir};

/// Runs `action` while the content of `dir` cannot be listed but can still be reached.
#[cfg(unix)]
async fn while_unlistable<T>(dir: &Path, action: impl Future<Output = T>) -> io::Result<T> {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(dir, Permissions::from_mode(0o311))?;
    let output = action.await;
    fs::set_permissions(dir, Permissions::from_mode(0o755))?;
    Ok(output)
}

#[cfg(windows)]
async fn while_unlistable<T>(dir: &Path, action: impl Future<Output = T>) -> io::Result<T> {
    use std::process::{Command, Stdio};

    const EVERYONE: &str = "*S-1-1-0";
    let icacls = |args: [&str; 2]| {
        let status = Command::new("icacls")
            .arg(dir)
            .args(args)
            .stdout(Stdio::null())
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!("icacls exited with {status}")))
        }
    };
    icacls(["/deny", &format!("{EVERYONE}:(RD)")])?;
    let output = action.await;
    icacls(["/remove:d", EVERYONE])?;
    Ok(output)
}

#[tokio::test]
async fn listing_a_host_directory_returns_the_directories_in_it() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let canonical = dunce::canonicalize(&workspace.0)?;
    let data = workspace.0.join("data");
    for name in ["beta", "Alpha", "data", "gone"] {
        fs::create_dir(workspace.0.join(name))?;
    }
    fs::write(workspace.0.join("file.txt"), "x")?;
    link_dir(&workspace.0.join("beta"), &workspace.0.join("Link"))?;
    link_dir(&data, &workspace.0.join("data-link"))?;
    link_dir(&workspace.0.join("gone"), &workspace.0.join("dangling"))?;
    fs::remove_dir(workspace.0.join("gone"))?;

    let list = list_host_directories(Some(&workspace.0.join(".")), Some(&data)).await?;

    assert_eq!(list.current.as_deref(), canonical.to_str());
    assert_eq!(
        list.parent.as_deref(),
        canonical.parent().and_then(Path::to_str)
    );
    let entries: Vec<(&str, &Path)> = list
        .entries
        .iter()
        .map(|entry| (entry.name.as_str(), Path::new(&entry.path)))
        .collect();
    assert_eq!(
        entries,
        [
            ("Alpha", canonical.join("Alpha").as_path()),
            ("beta", canonical.join("beta").as_path()),
            ("Link", canonical.join("Link").as_path()),
        ]
    );

    let unfiltered = list_host_directories(Some(&workspace.0), None).await?;
    assert_eq!(unfiltered.entries.len(), 5, "{unfiltered:?}");
    Ok(())
}

#[tokio::test]
async fn an_unreadable_directory_is_not_offered_as_the_parent() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let locked = workspace.0.join("locked");
    let open = locked.join("open");
    fs::create_dir_all(open.join("inner"))?;
    let canonical = dunce::canonicalize(&open)?;

    let (above, list) = while_unlistable(&locked, async {
        (
            list_host_directories(Some(&locked), None).await,
            list_host_directories(Some(&open), None).await,
        )
    })
    .await?;

    assert!(matches!(above, Err(HostDirectoryError::Io(_))), "{above:?}");
    let list = list?;
    assert_eq!(list.current.as_deref(), canonical.to_str());
    assert_eq!(list.parent, None);
    let names: Vec<&str> = list.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["inner"]);
    Ok(())
}

#[tokio::test]
async fn listing_a_missing_path_or_a_file_fails() -> Result<(), Box<dyn Error>> {
    let workspace = Workspace::new()?;
    let file = workspace.0.join("file.txt");
    fs::write(&file, "x")?;

    for path in [&file, &workspace.0.join("missing")] {
        let listed = list_host_directories(Some(path), None).await;
        assert!(
            matches!(listed, Err(HostDirectoryError::Io(_))),
            "{path:?}: {listed:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn listing_the_forbidden_directory_or_anything_inside_it_fails() -> Result<(), Box<dyn Error>>
{
    let workspace = Workspace::new()?;
    let data = workspace.0.join("data");
    fs::create_dir_all(data.join("sessions"))?;
    fs::create_dir(workspace.0.join("data-backup"))?;
    let link = workspace.0.join("link");
    link_dir(&data, &link)?;

    for path in [
        &data,
        &data.join("sessions"),
        &link,
        &link.join("sessions"),
        &workspace.0.join("data-backup").join("..").join("data"),
    ] {
        let listed = list_host_directories(Some(path), Some(&data)).await;
        assert!(
            matches!(listed, Err(HostDirectoryError::Forbidden)),
            "{path:?}: {listed:?}"
        );
    }
    let sibling = workspace.0.join("data-backup");
    let listed = list_host_directories(Some(&sibling), Some(&data)).await;
    assert!(listed.is_ok(), "only the name starts alike: {listed:?}");
    Ok(())
}

#[tokio::test]
async fn listing_starts_at_the_drives_or_the_home_directory() -> Result<(), Box<dyn Error>> {
    let temp = dunce::canonicalize(env::temp_dir())?;
    let root = temp.ancestors().last().ok_or("no root")?;

    let start = list_host_directories(None, None).await?;
    let at_root = list_host_directories(Some(root), None).await?;

    assert_eq!(at_root.current.as_deref(), root.to_str());
    assert_eq!(at_root.parent, None, "nothing above a root");
    if cfg!(windows) {
        let home = env::home_dir().ok_or("no home directory")?;
        assert_eq!((start.current, start.parent), (None, None));
        let paths: Vec<&Path> = start.entries.iter().map(|e| Path::new(&e.path)).collect();
        assert_eq!(paths.first(), Some(&home.as_path()), "{paths:?}");
        assert!(paths.contains(&root), "{paths:?}");
    } else {
        assert!(start.current.is_some(), "{start:?}");
    }
    Ok(())
}
