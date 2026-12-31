//! JSON of the wire contracts as web and desktop clients read and write it.

use std::collections::HashMap;
use std::fmt::Debug;

use lemma_core::wire::{
    BranchTarget, ClientFrame, ContentBlock, CreateWorkspaceRequest, DeleteWorkspaceRequest,
    DirectoryEntry, EndedRun, EnvVar, Environment, InputDelivery, ListDirectoriesReply,
    ListDirectoriesRequest, ListProvidersReply, Message, MessageRole, MessageStatus, Model,
    ModelChoice, Provider, ProviderEndpoint, Reply, Request, SendInputRequest, ServerFrame,
    Session, SessionControl, SessionEvent, SessionEventKind, SessionEvents, SessionFrame,
    SessionListFrame, SessionReset, SessionSettings, SetDefaultModelRequest,
    SetSessionDirectoriesRequest, ShellOption, TakeControlRequest, ToolResult, TurnOutcome,
    UpdateEnvironmentRequest, UpdateProviderEndpointRequest, WatchFrame, WatchRequest,
    WatchSessionRequest, Workspace,
};
use lemma_core::{
    ApiFormat, Failure, FailureReason, Field, FieldRule, FieldViolation, ModelCapabilities,
    ParamValue, TurnParams, Usage, WebSearchMode,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn assert_line<T>(frame: &T, line: &Value) -> Result<(), serde_json::Error>
where
    T: Serialize + DeserializeOwned + PartialEq + Debug,
{
    assert_eq!(&serde_json::to_value(frame)?, line, "written line");
    assert_eq!(
        &serde_json::from_str::<T>(&line.to_string())?,
        frame,
        "read line"
    );
    Ok(())
}

#[test]
fn client_frames_carry_an_operation_a_pull_or_a_cancel() -> Result<(), serde_json::Error> {
    assert_line(
        &ClientFrame::Call {
            id: 1,
            request: Request::ListProviders,
        },
        &json!({ "id": 1, "method": "listProviders" }),
    )?;
    assert_line(
        &ClientFrame::Call {
            id: 2,
            request: Request::SendInput(SendInputRequest {
                session_id: "s".to_owned(),
                content: "hello".to_owned(),
                endpoint_id: "p:openai-responses".to_owned(),
                model: "m".to_owned(),
                delivery: InputDelivery::FollowUp,
                branch: BranchTarget::Message("parent".to_owned()),
                web_search_mode: WebSearchMode::Builtin,
                params: TurnParams::Explicit(HashMap::from([
                    ("temperature".to_owned(), ParamValue::Float(0.5)),
                    (
                        "stop".to_owned(),
                        ParamValue::Strings(vec!["END".to_owned()]),
                    ),
                ])),
            }),
        },
        &json!({
            "id": 2,
            "method": "sendInput",
            "params": {
                "sessionId": "s",
                "content": "hello",
                "endpointId": "p:openai-responses",
                "model": "m",
                "delivery": "followUp",
                "branch": { "case": "message", "value": "parent" },
                "webSearchMode": "builtin",
                "params": {
                    "case": "explicit",
                    "value": {
                        "temperature": { "case": "float", "value": 0.5 },
                        "stop": { "case": "strings", "value": ["END"] }
                    }
                }
            }
        }),
    )?;
    assert_line(
        &ClientFrame::Watch {
            id: 3,
            request: WatchRequest::WatchSession(WatchSessionRequest {
                session_id: "s".to_owned(),
                after_seq: 7,
                epoch: (1 << 53) - 1,
            }),
        },
        &json!({
            "id": 3,
            "method": "watchSession",
            "params": { "sessionId": "s", "afterSeq": 7, "epoch": 9_007_199_254_740_991_i64 }
        }),
    )?;
    assert_line(
        &ClientFrame::Watch {
            id: 4,
            request: WatchRequest::WatchSessions,
        },
        &json!({ "id": 4, "method": "watchSessions" }),
    )?;
    assert_line(
        &ClientFrame::Pull { id: 4, pull: true },
        &json!({ "id": 4, "pull": true }),
    )?;
    assert_line(
        &ClientFrame::Cancel {
            id: 4,
            cancel: true,
        },
        &json!({ "id": 4, "cancel": true }),
    )
}

#[test]
fn a_provider_lists_its_endpoints_and_an_update_addresses_one() -> Result<(), serde_json::Error> {
    assert_line(
        &Request::UpdateProviderEndpoint(UpdateProviderEndpointRequest {
            endpoint_id: "deepseek:anthropic-messages".to_owned(),
            base_url: None,
            api_key: Some("sk".to_owned()),
            enabled: None,
            api_path: None,
            models: None,
        }),
        &json!({
            "method": "updateProviderEndpoint",
            "params": { "endpointId": "deepseek:anthropic-messages", "apiKey": "sk" }
        }),
    )?;
    assert_line(
        &Provider {
            id: "deepseek".to_owned(),
            name: "DeepSeek".to_owned(),
            builtin: true,
            resettable: true,
            endpoints: vec![ProviderEndpoint {
                id: "deepseek:anthropic-messages".to_owned(),
                api_format: ApiFormat::AnthropicMessages,
                enabled: true,
                base_url: "https://api.deepseek.com/anthropic".to_owned(),
                api_path: String::new(),
                api_key: "sk".to_owned(),
                models: Vec::new(),
            }],
        },
        &json!({
            "id": "deepseek",
            "name": "DeepSeek",
            "builtin": true,
            "resettable": true,
            "endpoints": [{
                "id": "deepseek:anthropic-messages",
                "apiFormat": "anthropic-messages",
                "enabled": true,
                "baseUrl": "https://api.deepseek.com/anthropic",
                "apiPath": "",
                "apiKey": "sk",
                "models": []
            }]
        }),
    )
}

#[test]
fn a_model_leaves_out_an_unknown_context_window() -> Result<(), serde_json::Error> {
    for (context_window, written) in [(Some(128_000), Some(json!(128_000))), (None, None)] {
        let model = Model {
            id: "m".to_owned(),
            name: "M".to_owned(),
            enabled: true,
            context_window,
            vendor: String::new(),
            release_date: String::new(),
            capabilities: ModelCapabilities::default(),
            params: Vec::new(),
        };

        let line = serde_json::to_value(&model)?;

        assert_eq!(line.get("contextWindow"), written.as_ref());
        assert_eq!(serde_json::from_value::<Model>(line)?, model);
    }
    Ok(())
}

#[test]
fn the_session_list_names_who_controls_each_session() -> Result<(), serde_json::Error> {
    assert_line(
        &ClientFrame::Call {
            id: 1,
            request: Request::TakeControl(TakeControlRequest {
                session_id: "s".to_owned(),
            }),
        },
        &json!({ "id": 1, "method": "takeControl", "params": { "sessionId": "s" } }),
    )?;
    let controlled = |id: &str, control| Session {
        id: id.to_owned(),
        title: String::new(),
        leaf_id: None,
        updated_at: 7,
        directories: Vec::new(),
        active_message_id: None,
        last_run: None,
        control,
        draft: "half".to_owned(),
    };
    assert_line(
        &ServerFrame::Batch {
            id: 2,
            batch: WatchFrame::WatchSessions(SessionListFrame {
                reset: true,
                sessions: vec![
                    Session {
                        last_run: Some(EndedRun {
                            outcome: TurnOutcome::Aborted,
                            ended_at: 5,
                        }),
                        directories: vec!["/a".to_owned(), "/b".to_owned()],
                        ..controlled("a", SessionControl::Yours)
                    },
                    controlled("b", SessionControl::Free),
                    controlled("c", SessionControl::Elsewhere),
                ],
                deleted: vec!["d".to_owned()],
            }),
        },
        &json!({
            "id": 2,
            "batch": {
                "case": "watchSessions",
                "value": {
                    "reset": true,
                    "sessions": [
                        {
                            "id": "a", "title": "", "updatedAt": 7, "control": "yours",
                            "draft": "half", "directories": ["/a", "/b"],
                            "lastRun": { "outcome": { "case": "aborted" }, "endedAt": 5 }
                        },
                        {
                            "id": "b", "title": "", "updatedAt": 7, "control": "free",
                            "draft": "half", "directories": []
                        },
                        {
                            "id": "c", "title": "", "updatedAt": 7, "control": "elsewhere",
                            "draft": "half", "directories": []
                        }
                    ],
                    "deleted": ["d"]
                }
            }
        }),
    )
}

#[test]
fn directories_are_listed_from_a_place_and_replaced_as_a_set() -> Result<(), serde_json::Error> {
    let list = |path: Option<&str>| {
        Request::ListDirectories(ListDirectoriesRequest {
            path: path.map(str::to_owned),
        })
    };
    assert_line(
        &list(None),
        &json!({ "method": "listDirectories", "params": {} }),
    )?;
    assert_line(
        &list(Some("/home")),
        &json!({ "method": "listDirectories", "params": { "path": "/home" } }),
    )?;
    assert_line(
        &Reply::ListDirectories(ListDirectoriesReply {
            current: Some("/home".to_owned()),
            parent: None,
            entries: vec![DirectoryEntry {
                name: "me".to_owned(),
                path: "/home/me".to_owned(),
            }],
        }),
        &json!({
            "case": "listDirectories",
            "value": { "current": "/home", "entries": [{ "name": "me", "path": "/home/me" }] }
        }),
    )?;
    assert_line(
        &Request::SetSessionDirectories(SetSessionDirectoriesRequest {
            session_id: "s".to_owned(),
            directories: vec!["/home/me".to_owned()],
        }),
        &json!({
            "method": "setSessionDirectories",
            "params": { "sessionId": "s", "directories": ["/home/me"] }
        }),
    )
}

#[test]
fn workspaces_are_listed_created_and_deleted_by_name() -> Result<(), serde_json::Error> {
    let workspace = Workspace {
        name: "笔记".to_owned(),
        path: "/data/workspaces/笔记".to_owned(),
    };
    let value = json!({ "name": "笔记", "path": "/data/workspaces/笔记" });
    assert_line(
        &Request::ListWorkspaces,
        &json!({ "method": "listWorkspaces" }),
    )?;
    assert_line(
        &Reply::ListWorkspaces(vec![workspace.clone()]),
        &json!({ "case": "listWorkspaces", "value": [value] }),
    )?;
    assert_line(
        &Request::CreateWorkspace(CreateWorkspaceRequest {
            name: "笔记".to_owned(),
        }),
        &json!({ "method": "createWorkspace", "params": { "name": "笔记" } }),
    )?;
    assert_line(
        &Reply::CreateWorkspace(workspace),
        &json!({ "case": "createWorkspace", "value": value }),
    )?;
    assert_line(
        &Request::DeleteWorkspace(DeleteWorkspaceRequest {
            name: "笔记".to_owned(),
        }),
        &json!({ "method": "deleteWorkspace", "params": { "name": "笔记" } }),
    )?;
    assert_line(
        &Reply::DeleteWorkspace,
        &json!({ "case": "deleteWorkspace" }),
    )
}

#[test]
fn the_environment_is_read_and_replaced_as_a_whole() -> Result<(), serde_json::Error> {
    let extra_path = vec!["/opt/bin".to_owned()];
    let variables = vec![EnvVar {
        key: "FOO".to_owned(),
        value: " bar ".to_owned(),
    }];
    let settings = json!({
        "shell": "zsh",
        "extraPath": ["/opt/bin"],
        "variables": [{ "key": "FOO", "value": " bar " }]
    });
    let value = json!({
        "shell": "zsh",
        "resolvedShell": "zsh",
        "availableShells": [{ "id": "zsh", "label": "Zsh" }],
        "extraPath": ["/opt/bin"],
        "variables": [{ "key": "FOO", "value": " bar " }]
    });
    let environment = Environment {
        shell: Some("zsh".to_owned()),
        resolved_shell: "zsh".to_owned(),
        available_shells: vec![ShellOption {
            id: "zsh".to_owned(),
            label: "Zsh".to_owned(),
        }],
        extra_path: extra_path.clone(),
        variables: variables.clone(),
    };
    assert_line(
        &Environment {
            shell: None,
            ..environment.clone()
        },
        &json!({
            "resolvedShell": "zsh",
            "availableShells": [{ "id": "zsh", "label": "Zsh" }],
            "extraPath": ["/opt/bin"],
            "variables": [{ "key": "FOO", "value": " bar " }]
        }),
    )?;
    assert_line(
        &Request::GetEnvironment,
        &json!({ "method": "getEnvironment" }),
    )?;
    assert_line(
        &Reply::GetEnvironment(environment.clone()),
        &json!({ "case": "getEnvironment", "value": value }),
    )?;
    assert_line(
        &Request::UpdateEnvironment(UpdateEnvironmentRequest {
            shell: Some("zsh".to_owned()),
            extra_path,
            variables,
        }),
        &json!({ "method": "updateEnvironment", "params": settings }),
    )?;
    assert_line(
        &Reply::UpdateEnvironment(environment),
        &json!({ "case": "updateEnvironment", "value": value }),
    )
}

#[test]
fn workspace_and_environment_failures_name_their_reason_and_row() -> Result<(), serde_json::Error> {
    for (reason, name) in [
        (FailureReason::WorkspaceNotFound, "workspace_not_found"),
        (FailureReason::WorkspaceInUse, "workspace_in_use"),
    ] {
        assert_line(&reason, &json!(name))?;
    }
    for (field, line) in [
        (Field::WorkspaceName, json!("workspace_name")),
        (Field::EnvironmentShell, json!("environment_shell")),
        (
            Field::EnvironmentPath { index: 1 },
            json!({ "environment_path": { "index": 1 } }),
        ),
        (
            Field::EnvironmentVariableKey { index: 2 },
            json!({ "environment_variable_key": { "index": 2 } }),
        ),
        (
            Field::EnvironmentVariableValue { index: 3 },
            json!({ "environment_variable_value": { "index": 3 } }),
        ),
    ] {
        assert_line(&field, &line)?;
    }
    Ok(())
}

#[test]
fn a_reply_carries_the_usage_its_log_record_holds() -> Result<(), serde_json::Error> {
    assert_line(
        &Message {
            id: "a".to_owned(),
            parent_id: Some("u".to_owned()),
            role: MessageRole::Assistant,
            blocks: Vec::new(),
            endpoint_id: None,
            model: None,
            usage: Some(Usage {
                input: 12,
                output: 3,
                cache_read: Some(8),
                cache_write: None,
                reasoning: None,
            }),
            status: MessageStatus::Done,
            created_at: 7,
            failure: None,
            tool_result: None,
            label: None,
            content_filtered: false,
        },
        &json!({
            "id": "a",
            "parentId": "u",
            "role": "assistant",
            "blocks": [],
            "usage": { "input": 12, "output": 3, "cache_read": 8 },
            "status": "done",
            "createdAt": 7,
            "contentFiltered": false
        }),
    )
}

#[test]
fn server_frames_carry_a_result_a_batch_an_end_or_an_error() -> Result<(), serde_json::Error> {
    assert_line(
        &ServerFrame::Result {
            id: 1,
            result: Box::new(Reply::DeleteSession),
        },
        &json!({ "id": 1, "result": { "case": "deleteSession" } }),
    )?;
    assert_line(
        &ServerFrame::Batch {
            id: 2,
            batch: WatchFrame::WatchSession(SessionFrame::Events(SessionEvents {
                epoch: 5,
                events: vec![SessionEvent {
                    seq: 1,
                    occurred_at: 1_700_000_000_000,
                    kind: SessionEventKind::MessageSettled(Box::new(Message {
                        id: "m".to_owned(),
                        parent_id: None,
                        role: MessageRole::Tool,
                        blocks: vec![ContentBlock::Text("done".to_owned())],
                        endpoint_id: None,
                        model: None,
                        usage: None,
                        status: MessageStatus::Done,
                        created_at: 1_700_000_000_000,
                        failure: None,
                        tool_result: Some(ToolResult {
                            tool_call_id: "c".to_owned(),
                            tool_name: "bash".to_owned(),
                            is_error: false,
                            details: Some(r#"{"exit":0}"#.to_owned()),
                            started_at: None,
                            finished_at: None,
                        }),
                        label: None,
                        content_filtered: false,
                    })),
                }],
            })),
        },
        &json!({
            "id": 2,
            "batch": {
                "case": "watchSession",
                "value": {
                    "case": "events",
                    "value": {
                    "epoch": 5,
                    "events": [{
                        "seq": 1,
                        "occurredAt": 1_700_000_000_000_i64,
                        "kind": {
                            "case": "messageSettled",
                            "value": {
                                "id": "m",
                                "role": "tool",
                                "blocks": [{ "case": "text", "value": "done" }],
                                "status": "done",
                                "createdAt": 1_700_000_000_000_i64,
                                "toolResult": {
                                    "toolCallId": "c",
                                    "toolName": "bash",
                                    "isError": false,
                                    "details": "{\"exit\":0}"
                                },
                                "contentFiltered": false
                            }
                        }
                    }]
                    }
                }
            }
        }),
    )?;
    assert_line(
        &ServerFrame::Batch {
            id: 2,
            batch: WatchFrame::WatchSession(SessionFrame::Reset(SessionReset { epoch: 6 })),
        },
        &json!({
            "id": 2,
            "batch": {
                "case": "watchSession",
                "value": { "case": "reset", "value": { "epoch": 6 } }
            }
        }),
    )?;
    assert_line(
        &ServerFrame::End { id: 2, end: true },
        &json!({ "id": 2, "end": true }),
    )?;
    assert_line(
        &ServerFrame::Error {
            id: 3,
            error: Failure::new(
                FailureReason::InvalidFields(vec![FieldViolation::new(
                    Field::ModelId { model_index: 0 },
                    FieldRule::Required,
                )]),
                String::new(),
            ),
        },
        &json!({
            "id": 3,
            "error": {
                "reason": {
                    "invalid_fields": [
                        { "field": { "model_id": { "model_index": 0 } }, "rule": "required" }
                    ]
                },
                "detail": ""
            }
        }),
    )
}

#[test]
fn a_float_parameter_reads_the_integer_javascript_writes_for_a_whole_number()
-> Result<(), serde_json::Error> {
    assert_eq!(
        serde_json::from_str::<ParamValue>(r#"{"case":"float","value":1}"#)?,
        ParamValue::Float(1.0)
    );
    Ok(())
}

#[test]
fn the_default_model_is_optional_on_provider_lists_and_updates() -> Result<(), serde_json::Error> {
    let choice = ModelChoice {
        endpoint_id: "deepseek:anthropic-messages".to_owned(),
        model: "deepseek-flash".to_owned(),
    };
    let choice_json = json!({
        "endpointId": "deepseek:anthropic-messages",
        "model": "deepseek-flash"
    });
    assert_line(
        &Reply::ListProviders(ListProvidersReply {
            providers: Vec::new(),
            default_model: None,
            capability_catalog: Vec::new(),
            param_catalog: Vec::new(),
        }),
        &json!({
            "case": "listProviders",
            "value": { "providers": [], "capabilityCatalog": [], "paramCatalog": [] }
        }),
    )?;
    assert_line(
        &Reply::ListProviders(ListProvidersReply {
            providers: Vec::new(),
            default_model: Some(choice.clone()),
            capability_catalog: Vec::new(),
            param_catalog: Vec::new(),
        }),
        &json!({
            "case": "listProviders",
            "value": {
                "providers": [],
                "defaultModel": choice_json,
                "capabilityCatalog": [],
                "paramCatalog": []
            }
        }),
    )?;
    assert_line(
        &Request::SetDefaultModel(SetDefaultModelRequest {
            model: Some(choice),
        }),
        &json!({
            "method": "setDefaultModel",
            "params": { "model": choice_json }
        }),
    )?;
    assert_line(
        &Request::SetDefaultModel(SetDefaultModelRequest { model: None }),
        &json!({ "method": "setDefaultModel", "params": {} }),
    )?;
    assert_line(
        &Reply::SetDefaultModel,
        &json!({ "case": "setDefaultModel" }),
    )
}

#[test]
fn the_model_of_session_settings_is_optional() -> Result<(), serde_json::Error> {
    assert_line(&SessionSettings::default(), &json!({ "params": {} }))?;
    assert_line(
        &SessionSettings {
            model: Some(ModelChoice {
                endpoint_id: "deepseek:anthropic-messages".to_owned(),
                model: "deepseek-flash".to_owned(),
            }),
            ..SessionSettings::default()
        },
        &json!({
            "model": { "endpointId": "deepseek:anthropic-messages", "model": "deepseek-flash" },
            "params": {}
        }),
    )
}
