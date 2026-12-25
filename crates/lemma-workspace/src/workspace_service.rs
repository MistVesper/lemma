use std::io;
use std::path::{Path, PathBuf};

use lemma_core::FieldRule;
use lemma_core::wire::Workspace;
use tokio::fs;
use uuid::Uuid;

use crate::workspace_error::WorkspaceError;
use crate::workspace_name::validate_workspace_name;

/// The directories sessions work in: host directories, the named workspaces in
/// `<data_dir>/workspaces/`, and the generated directories in `<data_dir>/scratch/`.
#[derive(Debug, Clone)]
pub struct WorkspaceService {
    data_dir: PathBuf,
    /// Canonical, as the paths compared with it are.
    workspaces_dir: PathBuf,
}

impl WorkspaceService {
    /// Resolves the directories under `data_dir`, creating `data_dir` when it is missing.
    ///
    /// # Errors
    ///
    /// [`WorkspaceError::Store`] when `data_dir` cannot be created or resolved.
    pub async fn open(data_dir: &Path) -> Result<Self, WorkspaceError> {
        fs::create_dir_all(data_dir).await?;
        let data_dir = fs::canonicalize(data_dir).await?;
        Ok(Self {
            workspaces_dir: data_dir.join("workspaces"),
            data_dir,
        })
    }

    /// The canonical data directory, in which sessions can bind only workspaces.
    #[must_use]
    pub fn data_dir(&self) -> &Path {
        dunce::simplified(&self.data_dir)
    }

    /// Path to `<data_dir>/scratch/<id>`, the directory generated for a session without a
    /// bound directory.
    #[must_use]
    pub fn scratch_path(&self, id: Uuid) -> PathBuf {
        self.data_dir().join("scratch").join(id.to_string())
    }

    /// Path to `<data_dir>/workspaces`, which holds the named workspaces.
    #[must_use]
    pub fn workspaces_dir(&self) -> &Path {
        dunce::simplified(&self.workspaces_dir)
    }

    /// Deletes `<data_dir>/scratch/<id>` with everything in it, if it exists.
    ///
    /// # Errors
    ///
    /// The [`io::Error`] that kept the directory from being deleted.
    pub async fn delete_scratch(&self, id: Uuid) -> io::Result<()> {
        match fs::remove_dir_all(self.scratch_path(id)).await {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            deleted => deleted,
        }
    }

    /// The canonical forms of `paths`, sorted and without duplicates.
    ///
    /// # Errors
    ///
    /// [`WorkspaceError::DirectoryNotFound`] when a path is not an absolute path to
    /// an existing directory, and [`WorkspaceError::DataDirForbidden`] when it leads
    /// to the data directory or inside it, except inside `workspaces/<name>`.
    pub async fn normalize_directories(
        &self,
        paths: &[impl AsRef<Path>],
    ) -> Result<Vec<String>, WorkspaceError> {
        let mut directories = Vec::with_capacity(paths.len());
        for path in paths {
            directories.push(self.normalize_directory(path.as_ref()).await?);
        }
        directories.sort_unstable();
        directories.dedup();
        Ok(directories)
    }

    /// Lists the directories in `<data_dir>/workspaces/`, sorted by name regardless of case.
    /// Entries that lead outside it or have a path that is not Unicode are left out.
    ///
    /// # Errors
    ///
    /// [`WorkspaceError::Store`] when the directory exists but cannot be read.
    pub async fn list(&self) -> Result<Vec<Workspace>, WorkspaceError> {
        let mut read_dir = match fs::read_dir(&self.workspaces_dir).await {
            Ok(dir) => dir,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(WorkspaceError::from(e)),
        };
        let mut workspaces = Vec::new();
        while let Some(entry) = read_dir.next_entry().await? {
            let Some(canonical) = self.workspace_target(&entry.path()).await else {
                continue;
            };
            let name = entry.file_name().into_string().ok();
            if let (Some(name), Some(path)) = (name, path_text(&canonical)) {
                workspaces.push(Workspace { name, path });
            }
        }
        workspaces.sort_by_cached_key(|entry| (entry.name.to_lowercase(), entry.name.clone()));
        Ok(workspaces)
    }

    /// Creates the empty workspace `raw_name`, trimmed.
    ///
    /// # Errors
    ///
    /// [`WorkspaceError::InvalidName`] when the name is not a valid directory name on
    /// every supported system or is taken, and [`WorkspaceError::Store`] when I/O fails.
    pub async fn create(&self, raw_name: &str) -> Result<Workspace, WorkspaceError> {
        let name = validate_workspace_name(raw_name).map_err(WorkspaceError::InvalidName)?;
        fs::create_dir_all(&self.workspaces_dir).await?;
        let dir = self.workspaces_dir.join(&name);
        fs::create_dir(&dir).await.map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => WorkspaceError::InvalidName(FieldRule::Taken),
            _ => WorkspaceError::from(e),
        })?;
        let canonical = fs::canonicalize(&dir).await?;
        let path = path_text(&canonical).ok_or_else(|| {
            WorkspaceError::Store(format!("path is not Unicode: {}", canonical.display()))
        })?;
        Ok(Workspace { name, path })
    }

    /// Permanently deletes the workspace `raw_name` with everything in it, unless `is_bound` tells
    /// that a session is bound to the directory it is given or one inside it.
    ///
    /// # Errors
    ///
    /// [`WorkspaceError::NotFound`] when no such workspace exists,
    /// [`WorkspaceError::InUse`] when `is_bound` returns `true`, and
    /// [`WorkspaceError::Store`] when I/O fails.
    pub async fn delete(
        &self,
        raw_name: &str,
        is_bound: impl FnOnce(&Path) -> bool,
    ) -> Result<(), WorkspaceError> {
        let name = validate_workspace_name(raw_name).map_err(|_| WorkspaceError::NotFound)?;
        let canonical = self
            .workspace_target(&self.workspaces_dir.join(name))
            .await
            .ok_or(WorkspaceError::NotFound)?;
        if is_bound(dunce::simplified(&canonical)) {
            return Err(WorkspaceError::InUse);
        }
        fs::remove_dir_all(&canonical).await?;
        Ok(())
    }

    /// The canonical path of the directory `path` leads to, if that is a workspace.
    async fn workspace_target(&self, path: &Path) -> Option<PathBuf> {
        let canonical = fs::canonicalize(path).await.ok()?;
        let is_dir = fs::metadata(&canonical).await.ok()?.is_dir();
        (is_dir && canonical.parent() == Some(&self.workspaces_dir)).then_some(canonical)
    }

    async fn normalize_directory(&self, path: &Path) -> Result<String, WorkspaceError> {
        let not_found = || WorkspaceError::DirectoryNotFound(path.display().to_string());
        if !path.is_absolute() {
            return Err(not_found());
        }
        let canonical = fs::canonicalize(path).await.map_err(|_| not_found())?;
        let is_dir = fs::metadata(&canonical)
            .await
            .is_ok_and(|meta| meta.is_dir());
        if !is_dir {
            return Err(not_found());
        }
        let in_workspace =
            canonical.starts_with(&self.workspaces_dir) && canonical != self.workspaces_dir;
        if canonical.starts_with(&self.data_dir) && !in_workspace {
            return Err(WorkspaceError::DataDirForbidden(path.display().to_string()));
        }
        dunce::simplified(&canonical)
            .to_str()
            .map(str::to_owned)
            .ok_or_else(not_found)
    }
}

fn path_text(canonical: &Path) -> Option<String> {
    dunce::simplified(canonical).to_str().map(str::to_owned)
}
