use std::io;
use std::path::{Path, PathBuf};

use lemma_core::FieldRule;
use lemma_core::wire::Workspace;
use tokio::fs;

use crate::session::session_error::SessionError;
use crate::session::workspace_name::validate_workspace_name;

use super::sessions::SessionService;

impl SessionService {
    /// Lists the directories in `<data_dir>/workspaces/`, sorted by name regardless of case.
    /// Entries that lead outside it or have a path that is not Unicode are left out.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when the directory exists but cannot be read.
    pub async fn list_workspaces(&self) -> Result<Vec<Workspace>, SessionError> {
        let mut read_dir = match fs::read_dir(&self.workspaces_dir).await {
            Ok(dir) => dir,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(SessionError::from(e)),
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
    /// [`SessionError::InvalidWorkspaceName`] when the name is not a valid directory name on
    /// every supported system or is taken, and [`SessionError::Store`] when I/O fails.
    pub async fn create_workspace(&self, raw_name: &str) -> Result<Workspace, SessionError> {
        let name = validate_workspace_name(raw_name).map_err(SessionError::InvalidWorkspaceName)?;
        fs::create_dir_all(&self.workspaces_dir).await?;
        let dir = self.workspaces_dir.join(&name);
        fs::create_dir(&dir).await.map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => SessionError::InvalidWorkspaceName(FieldRule::Taken),
            _ => SessionError::from(e),
        })?;
        let canonical = fs::canonicalize(&dir).await?;
        let path = path_text(&canonical).ok_or_else(|| {
            SessionError::Store(format!("path is not Unicode: {}", canonical.display()))
        })?;
        Ok(Workspace { name, path })
    }

    /// Permanently deletes the workspace `raw_name` with everything in it.
    ///
    /// # Errors
    ///
    /// [`SessionError::WorkspaceNotFound`] when no such workspace exists,
    /// [`SessionError::WorkspaceInUse`] when a session is bound to it or a directory inside
    /// it, and [`SessionError::Store`] when I/O fails.
    pub async fn delete_workspace(&self, raw_name: &str) -> Result<(), SessionError> {
        let name =
            validate_workspace_name(raw_name).map_err(|_| SessionError::WorkspaceNotFound)?;
        let canonical = self
            .workspace_target(&self.workspaces_dir.join(name))
            .await
            .ok_or(SessionError::WorkspaceNotFound)?;
        if self.is_bound(dunce::simplified(&canonical)) {
            return Err(SessionError::WorkspaceInUse);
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

    fn is_bound(&self, workspace: &Path) -> bool {
        self.listed()
            .values()
            .flat_map(|session| &session.directories)
            .any(|bound| Path::new(bound).starts_with(workspace))
    }
}

fn path_text(canonical: &Path) -> Option<String> {
    dunce::simplified(canonical).to_str().map(str::to_owned)
}
