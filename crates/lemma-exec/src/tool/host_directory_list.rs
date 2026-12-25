use std::env;
use std::fs::{self, DirEntry};
use std::io;
use std::path::{Path, PathBuf};

use tokio::task;

use crate::tool::host_directory_error::HostDirectoryError;

/// Directories a user can open from one place of the host file system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostDirectoryList {
    /// Canonical path of the listed directory; `None` for the Windows start list and for
    /// the empty start list of a host whose start places cannot be read.
    pub current: Option<String>,
    /// Path of the directory above `current`; `None` at a file system root and when that
    /// directory cannot be read.
    pub parent: Option<String>,
    /// Directories in `current`, sorted by name regardless of case. The Windows start
    /// list holds the home directory followed by the drive roots.
    pub entries: Vec<HostDirectoryEntry>,
}

/// One directory of a [`HostDirectoryList`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostDirectoryEntry {
    /// Name to display: the last path component, or the whole path in the Windows
    /// start list.
    pub name: String,
    /// Absolute path.
    pub path: String,
}

/// Lists the directories in `path`, or in the start place when `path` is `None`: on
/// Windows the home directory and the drive roots, elsewhere the content of the home
/// directory or of `/`, which is empty when neither may be read.
///
/// Links to directories are listed. Entries that lead to `forbidden_dir`, cannot be
/// read, have a name that is not Unicode, or on Windows have the hidden or system
/// attribute are left out.
///
/// # Errors
///
/// [`HostDirectoryError::Forbidden`] when `path` leads to `forbidden_dir` or inside it,
/// and [`HostDirectoryError::Io`] when the directory is missing, is not a directory,
/// cannot be read, or has a path that is not Unicode.
pub async fn list_host_directories(
    path: Option<&Path>,
    forbidden_dir: Option<&Path>,
) -> Result<HostDirectoryList, HostDirectoryError> {
    let path = path.map(Path::to_path_buf);
    let forbidden_dir = forbidden_dir.map(Path::to_path_buf);
    task::spawn_blocking(move || match path {
        Some(path) => list_children(&path, forbidden_dir.as_deref()),
        None => list_start(forbidden_dir.as_deref()),
    })
    .await
    .map_err(io::Error::from)?
}

fn list_children(
    path: &Path,
    forbidden_dir: Option<&Path>,
) -> Result<HostDirectoryList, HostDirectoryError> {
    let canonical = fs::canonicalize(path)?;
    let forbidden_dir = forbidden_dir.and_then(|dir| fs::canonicalize(dir).ok());
    if forbidden_dir
        .as_ref()
        .is_some_and(|forbidden| canonical.starts_with(forbidden))
    {
        return Err(HostDirectoryError::Forbidden);
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(&canonical)?.flatten() {
        if is_hidden(&entry) {
            continue;
        }
        let Some(target) = directory_target(&entry) else {
            continue;
        };
        if forbidden_dir.as_ref() == Some(&target) {
            continue;
        }
        let entry_path = entry.path();
        let name = entry.file_name().into_string().ok();
        if let (Some(name), Some(path)) = (name, simplified_text(&entry_path)) {
            entries.push(HostDirectoryEntry { name, path });
        }
    }
    entries.sort_by_cached_key(|entry| entry.name.to_lowercase());

    let current = simplified_text(&canonical).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("path is not Unicode: {}", canonical.display()),
        )
    })?;
    let parent = canonical
        .parent()
        .filter(|dir| fs::read_dir(dir).is_ok())
        .and_then(simplified_text);
    Ok(HostDirectoryList {
        current: Some(current),
        parent,
        entries,
    })
}

#[cfg(windows)]
fn list_start(_forbidden_dir: Option<&Path>) -> Result<HostDirectoryList, HostDirectoryError> {
    let drives = ('A'..='Z').map(|letter| PathBuf::from(format!("{letter}:\\")));
    let entries = env::home_dir()
        .into_iter()
        .chain(drives)
        .filter(|dir| dir.is_dir())
        .filter_map(|dir| dir.into_os_string().into_string().ok())
        .map(|path| HostDirectoryEntry {
            name: path.clone(),
            path,
        })
        .collect();
    Ok(HostDirectoryList {
        current: None,
        parent: None,
        entries,
    })
}

#[cfg(not(windows))]
fn list_start(forbidden_dir: Option<&Path>) -> Result<HostDirectoryList, HostDirectoryError> {
    list_home_or_root(env::home_dir().as_deref(), Path::new("/"), forbidden_dir)
}

#[cfg(not(windows))]
fn list_home_or_root(
    home: Option<&Path>,
    root: &Path,
    forbidden_dir: Option<&Path>,
) -> Result<HostDirectoryList, HostDirectoryError> {
    if let Some(home) = home
        && let Ok(list) = list_children(home, forbidden_dir)
    {
        return Ok(list);
    }
    match list_children(root, forbidden_dir) {
        Err(HostDirectoryError::Io(error)) if error.kind() == io::ErrorKind::PermissionDenied => {
            Ok(HostDirectoryList {
                current: None,
                parent: None,
                entries: Vec::new(),
            })
        }
        listed => listed,
    }
}

/// Whether `entry` itself, not the target of a link, has the hidden or system attribute.
#[cfg(windows)]
fn is_hidden(entry: &DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;

    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
    entry.metadata().is_ok_and(|metadata| {
        metadata.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0
    })
}

#[cfg(not(windows))]
fn is_hidden(_entry: &DirEntry) -> bool {
    false
}

/// The canonical path of the directory that `entry` is or links to, given that
/// `entry` was read from a canonical path.
fn directory_target(entry: &DirEntry) -> Option<PathBuf> {
    let file_type = entry.file_type().ok()?;
    if file_type.is_dir() {
        return Some(entry.path());
    }
    if !file_type.is_symlink() {
        return None;
    }
    fs::canonicalize(entry.path())
        .ok()
        .filter(|target| target.is_dir())
}

fn simplified_text(path: &Path) -> Option<String> {
    dunce::simplified(path).to_str().map(str::to_owned)
}

#[cfg(all(test, not(windows)))]
mod tests {
    use std::error::Error;
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    use uuid::Uuid;

    use super::*;

    #[test]
    fn unreadable_start_places_give_an_empty_list() -> Result<(), Box<dyn Error>> {
        let locked = env::temp_dir().join(format!("lemma-start-test-{}", Uuid::new_v4()));
        fs::create_dir(&locked)?;
        fs::set_permissions(&locked, Permissions::from_mode(0o311))?;

        let without_home = list_home_or_root(None, &locked, None);
        let with_unreadable_home = list_home_or_root(Some(&locked), &locked, None);
        fs::remove_dir(&locked)?;
        let missing = list_home_or_root(None, &locked, None);

        let empty = HostDirectoryList {
            current: None,
            parent: None,
            entries: Vec::new(),
        };
        assert_eq!(without_home?, empty);
        assert_eq!(with_unreadable_home?, empty);
        assert!(
            matches!(missing, Err(HostDirectoryError::Io(_))),
            "{missing:?}"
        );
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::error::Error;
    use std::process::Command;

    use uuid::Uuid;

    use super::*;

    #[test]
    fn hidden_and_system_directories_are_left_out() -> Result<(), Box<dyn Error>> {
        let root = env::temp_dir().join(format!("lemma-hidden-test-{}", Uuid::new_v4()));
        for (name, attribute) in [
            ("visible", None),
            ("hidden", Some("+h")),
            ("system", Some("+s")),
        ] {
            let dir = root.join(name);
            fs::create_dir_all(&dir)?;
            if let Some(attribute) = attribute {
                let status = Command::new("attrib").arg(attribute).arg(&dir).status()?;
                assert!(status.success(), "attrib {attribute}: {status}");
            }
        }

        let listed = list_children(&root, None);
        let hidden_itself = list_children(&root.join("hidden"), None);
        fs::remove_dir_all(&root)?;

        let names: Vec<_> = listed?.entries.into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["visible"]);
        assert!(hidden_itself.is_ok(), "a hidden directory can be opened");
        Ok(())
    }
}
