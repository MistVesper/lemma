use serde::{Deserialize, Serialize};

use crate::wire::directory_list::ListDirectoriesReply;
use crate::wire::environment::Environment;
use crate::wire::message::Message;
use crate::wire::provider::{Model, Provider};
use crate::wire::provider_catalog::ListProvidersReply;
use crate::wire::send_input::SendInputReply;
use crate::wire::session::{ListMessagesReply, Session, SessionSettings};
use crate::wire::web_provider::WebProvider;
use crate::wire::workspace::Workspace;

/// The result of the [`Request`](crate::wire::Request) variant of the same name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum Reply {
    /// Every provider and both catalogs.
    ListProviders(ListProvidersReply),
    /// The created provider.
    CreateProvider(Provider),
    /// The renamed provider.
    UpdateProvider(Provider),
    /// The provider with the updated endpoint.
    UpdateProviderEndpoint(Provider),
    /// The provider with the added endpoint.
    AddProviderEndpoint(Provider),
    /// The provider without the removed endpoint.
    RemoveProviderEndpoint(Provider),
    /// The restored provider.
    ResetProvider(Provider),
    /// The provider is gone.
    DeleteProvider,
    /// The model ids the endpoint reports.
    FetchModels(Vec<String>),
    /// One model per requested id, in request order.
    NewModels(Vec<Model>),
    /// The endpoint answered.
    CheckProvider,
    /// The default model is stored.
    SetDefaultModel,
    /// Every web provider.
    ListWebProviders(Vec<WebProvider>),
    /// The updated web provider.
    UpdateWebProvider(WebProvider),
    /// Every web provider with its new ranks.
    SetWebProviderOrder(Vec<WebProvider>),
    /// The created session.
    CreateSession(Session),
    /// The renamed session.
    RenameSession(Session),
    /// The message tree.
    ListMessages(ListMessagesReply),
    /// The session, now under the caller's control.
    TakeControl(Session),
    /// The caller does not control the session.
    ReleaseControl,
    /// The session with its new leaf.
    SetSessionLeaf(Session),
    /// The session with its new directories.
    SetSessionDirectories(Session),
    /// The directories in the requested place.
    ListDirectories(ListDirectoriesReply),
    /// Every workspace, sorted by name regardless of case.
    ListWorkspaces(Vec<Workspace>),
    /// The created workspace.
    CreateWorkspace(Workspace),
    /// The workspace is gone.
    DeleteWorkspace,
    /// The message with its new label.
    SetMessageLabel(Message),
    /// The session is gone.
    DeleteSession,
    /// The draft; empty when none is stored.
    GetDraft(String),
    /// The draft is stored.
    SetDraft,
    /// The session request settings; empty when none are stored.
    GetSessionSettings(SessionSettings),
    /// The session request settings are stored.
    SetSessionSettings,
    /// The accepted message.
    SendInput(SendInputReply),
    /// The run was told to stop; its watch reports the end.
    AbortSession,
    /// The execution environment.
    GetEnvironment(Environment),
    /// The execution environment as stored.
    UpdateEnvironment(Environment),
}
