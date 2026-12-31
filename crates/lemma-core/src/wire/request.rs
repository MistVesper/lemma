use serde::{Deserialize, Serialize};

use crate::wire::directory_list::ListDirectoriesRequest;
use crate::wire::environment::UpdateEnvironmentRequest;
use crate::wire::provider_request::{
    AddProviderEndpointRequest, CheckProviderRequest, CreateProviderRequest, DeleteProviderRequest,
    FetchModelsRequest, NewModelsRequest, RemoveProviderEndpointRequest, ResetProviderRequest,
    SetDefaultModelRequest, UpdateProviderEndpointRequest, UpdateProviderRequest,
};
use crate::wire::send_input::{AbortSessionRequest, SendInputRequest};
use crate::wire::session_request::{
    CreateSessionRequest, DeleteSessionRequest, GetDraftRequest, GetSessionSettingsRequest,
    ListMessagesRequest, ReleaseControlRequest, RenameSessionRequest, SetDraftRequest,
    SetMessageLabelRequest, SetSessionDirectoriesRequest, SetSessionLeafRequest,
    SetSessionSettingsRequest, TakeControlRequest,
};
use crate::wire::web_provider::{SetWebProviderOrderRequest, UpdateWebProviderRequest};
use crate::wire::workspace::{CreateWorkspaceRequest, DeleteWorkspaceRequest};

/// A call answered once, by the [`Reply`](crate::wire::Reply) variant of the same name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum Request {
    /// Lists every provider together with the capability and parameter catalogs.
    ListProviders,
    /// Creates a custom provider.
    CreateProvider(CreateProviderRequest),
    /// Renames a provider.
    UpdateProvider(UpdateProviderRequest),
    /// Changes the given fields of an endpoint.
    UpdateProviderEndpoint(UpdateProviderEndpointRequest),
    /// Adds an endpoint to a custom provider.
    AddProviderEndpoint(AddProviderEndpointRequest),
    /// Removes an endpoint of a custom provider with its API key.
    RemoveProviderEndpoint(RemoveProviderEndpointRequest),
    /// Restores a built-in provider to its preset, deleting the API keys of all its endpoints.
    ResetProvider(ResetProviderRequest),
    /// Deletes a custom provider with the API keys of all its endpoints.
    DeleteProvider(DeleteProviderRequest),
    /// Fetches the model ids an endpoint reports.
    FetchModels(FetchModelsRequest),
    /// Builds enabled models for ids an endpoint is about to list, with the defaults of its API
    /// format and the context windows models.dev publishes.
    NewModels(NewModelsRequest),
    /// Sends a minimal generation request to confirm the endpoint answers.
    CheckProvider(CheckProviderRequest),
    /// Stores or clears the default model for new sessions.
    SetDefaultModel(SetDefaultModelRequest),
    /// Lists every web provider in the order of [`WebProviderKind`](crate::wire::WebProviderKind).
    ListWebProviders,
    /// Changes the given fields of a web provider.
    UpdateWebProvider(UpdateWebProviderRequest),
    /// Replaces the fallback order of one web function.
    SetWebProviderOrder(SetWebProviderOrderRequest),
    /// Creates a session, which the caller controls.
    CreateSession(CreateSessionRequest),
    /// Renames a session.
    RenameSession(RenameSessionRequest),
    /// Reads the complete message tree of a session, and takes control of a free one.
    ListMessages(ListMessagesRequest),
    /// Takes control of a session from whichever connection has it. Changing a session another
    /// connection controls fails with
    /// [`SessionControlledElsewhere`](crate::FailureReason::SessionControlledElsewhere), and
    /// changing a free one takes control of it.
    TakeControl(TakeControlRequest),
    /// Frees a session the caller controls; any other session stays as it is.
    ReleaseControl(ReleaseControlRequest),
    /// Moves the active leaf of an idle session.
    SetSessionLeaf(SetSessionLeafRequest),
    /// Replaces the directories the tools of an idle session work in.
    SetSessionDirectories(SetSessionDirectoriesRequest),
    /// Lists the directories a user can choose from on the engine's host. The engine's data
    /// directory is left out, and listing it or anything inside it fails with
    /// [`DataDirForbidden`](crate::FailureReason::DataDirForbidden).
    ListDirectories(ListDirectoriesRequest),
    /// Lists the workspaces a session can be bound to.
    ListWorkspaces,
    /// Creates an empty workspace.
    CreateWorkspace(CreateWorkspaceRequest),
    /// Deletes a workspace with everything in it. One that a session is bound to fails with
    /// [`WorkspaceInUse`](crate::FailureReason::WorkspaceInUse).
    DeleteWorkspace(DeleteWorkspaceRequest),
    /// Sets or clears the branch label of a message.
    SetMessageLabel(SetMessageLabelRequest),
    /// Deletes a session with all of its messages and its draft.
    DeleteSession(DeleteSessionRequest),
    /// Reads the unsent composer text of a session.
    GetDraft(GetDraftRequest),
    /// Stores or deletes the unsent composer text of a session.
    SetDraft(SetDraftRequest),
    /// Reads the request settings of a session.
    GetSessionSettings(GetSessionSettingsRequest),
    /// Stores or deletes the request settings of a session.
    SetSessionSettings(SetSessionSettingsRequest),
    /// Starts a turn or queues its message on the running one.
    SendInput(SendInputRequest),
    /// Cancels the running turn of a session and clears its queue, whoever controls the session.
    AbortSession(AbortSessionRequest),
    /// Reads the execution environment of the commands that tools run.
    GetEnvironment,
    /// Replaces the execution environment, which applies from the next run of each session.
    UpdateEnvironment(UpdateEnvironmentRequest),
}
