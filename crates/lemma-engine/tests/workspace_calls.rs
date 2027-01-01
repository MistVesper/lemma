//! Workspace and execution environment calls on an engine, and the failures clients receive.

mod common;

use std::error::Error;
use std::path::Path;
use std::{fs, slice};

use common::{assert_internal, broken_fields, call, open_engine, rejected};
use lemma_core::wire::{
    CreateSessionRequest, CreateWorkspaceRequest, DeleteWorkspaceRequest, EnvVar, Reply, Request,
    SetSessionDirectoriesRequest, UpdateEnvironmentRequest,
};
use lemma_core::{Failure, FailureReason, Field, FieldRule};
use lemma_engine::{CatalogRefresh, Engine};

fn create_workspace(name: &str) -> CreateWorkspaceRequest {
    CreateWorkspaceRequest {
        name: name.to_owned(),
    }
}

fn delete_workspace(name: &str) -> Request {
    Request::DeleteWorkspace(DeleteWorkspaceRequest {
        name: name.to_owned(),
    })
}

#[tokio::test]
async fn a_workspace_is_created_bound_and_deleted_once_no_session_uses_it()
-> Result<(), Box<dyn Error>> {
    let (_data, engine) = open_engine().await?;
    let workspace = call!(engine, CreateWorkspace(create_workspace(" 笔记 ")));
    assert_eq!(workspace.name, "笔记");
    assert_eq!(call!(engine, ListWorkspaces), slice::from_ref(&workspace));

    let session = call!(
        engine,
        CreateSession(CreateSessionRequest {
            directories: vec![workspace.path.clone()],
            settings: None,
        })
    );
    assert_eq!(session.directories, slice::from_ref(&workspace.path));
    assert_eq!(
        engine.call(delete_workspace("笔记")).await,
        Err(rejected(FailureReason::WorkspaceInUse))
    );

    call!(
        engine,
        SetSessionDirectories(SetSessionDirectoriesRequest {
            session_id: session.id,
            directories: Vec::new(),
        })
    );
    assert_eq!(
        engine.call(delete_workspace("笔记")).await,
        Ok(Reply::DeleteWorkspace)
    );
    assert!(!Path::new(&workspace.path).exists(), "deleted on disk");
    assert_eq!(
        engine.call(delete_workspace("笔记")).await,
        Err(rejected(FailureReason::WorkspaceNotFound))
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_refused_workspace_name_or_directory_names_its_cause() -> Result<(), Box<dyn Error>> {
    let (data, engine) = open_engine().await?;
    call!(engine, CreateWorkspace(create_workspace("notes")));

    for (name, rule) in [
        ("", FieldRule::Required),
        ("a/b", FieldRule::Malformed),
        ("notes", FieldRule::Taken),
    ] {
        let refused = engine
            .call(Request::CreateWorkspace(create_workspace(name)))
            .await;
        let expected = broken_fields(vec![(Field::WorkspaceName, rule)]);
        assert_eq!(refused, Err(expected), "{name:?}");
    }
    let root = data.0.join("workspaces").display().to_string();
    let bound = engine
        .call(Request::CreateSession(CreateSessionRequest {
            directories: vec![root.clone()],
            settings: None,
        }))
        .await;
    assert_eq!(
        bound,
        Err(Failure::new(FailureReason::DataDirForbidden, root))
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn the_environment_is_stored_and_a_restart_keeps_it() -> Result<(), Box<dyn Error>> {
    let (data, engine) = open_engine().await?;
    let initial = call!(engine, GetEnvironment);
    let shells = &initial.available_shells;
    assert_eq!(initial.shell, None);
    assert_eq!(initial.resolved_shell, shells[0].id, "the preferred one");
    let last = shells.last().ok_or("no shell")?.id.clone();

    let updated = call!(
        engine,
        UpdateEnvironment(UpdateEnvironmentRequest {
            shell: Some(last.clone()),
            extra_path: vec![" /opt/bin ".to_owned()],
            variables: vec![EnvVar {
                key: "FOO".to_owned(),
                value: "bar".to_owned(),
            }],
        })
    );
    assert_eq!(updated.extra_path, ["/opt/bin"]);
    assert_eq!(updated.shell.as_ref(), Some(&last));
    assert_eq!(updated.resolved_shell, last);
    assert_eq!(call!(engine, GetEnvironment), updated);
    engine.close().await;

    let reopened = Engine::open(&data.0, CatalogRefresh::Disabled).await?;
    assert_eq!(call!(reopened, GetEnvironment), updated);
    reopened.close().await;
    Ok(())
}

#[tokio::test]
async fn a_refused_environment_names_its_rows_and_a_failed_write_is_internal()
-> Result<(), Box<dyn Error>> {
    let (data, engine) = open_engine().await?;

    let refused = engine
        .call(Request::UpdateEnvironment(UpdateEnvironmentRequest {
            shell: Some("fish".to_owned()),
            extra_path: vec!["/ok".to_owned(), String::new()],
            variables: vec![EnvVar {
                key: "A B".to_owned(),
                value: "\0".to_owned(),
            }],
        }))
        .await;
    fs::create_dir(data.0.join("environment.json.tmp"))?;
    let unwritten = engine
        .call(Request::UpdateEnvironment(UpdateEnvironmentRequest {
            shell: None,
            extra_path: Vec::new(),
            variables: Vec::new(),
        }))
        .await;

    let expected = broken_fields(vec![
        (Field::EnvironmentShell, FieldRule::Malformed),
        (Field::EnvironmentPath { index: 1 }, FieldRule::Required),
        (
            Field::EnvironmentVariableKey { index: 0 },
            FieldRule::Malformed,
        ),
        (
            Field::EnvironmentVariableValue { index: 0 },
            FieldRule::Malformed,
        ),
    ]);
    assert_eq!(refused, Err(expected));
    assert_internal(&unwritten, "environment store: ");
    engine.close().await;
    Ok(())
}
