//! Contracts between the engine and its clients. A [`Request`] is answered by the [`Reply`]
//! variant of the same name, a [`WatchRequest`] by a stream of [`WatchFrame`]s, and either one
//! by a [`Failure`](crate::Failure).
//!
//! TypeScript and Kotlin clients use types generated from these definitions. A provider id
//! is a slug such as `openai`, and an endpoint id `<provider id>:<API format>`; other ids are UUID
//! strings. Timestamps are milliseconds since the Unix epoch.

mod client_frame;
mod content_block;
mod directory_list;
mod environment;
mod message;
mod provider;
mod provider_catalog;
mod provider_request;
mod reply;
mod request;
mod send_input;
mod server_frame;
mod session;
mod session_event;
mod session_request;
mod watch_frame;
mod watch_request;
mod web_provider;
mod workspace;

pub use crate::capability_key::CapabilityKey;
pub use crate::model_choice::ModelChoice;
pub use client_frame::ClientFrame;
pub use content_block::{
    ContentBlock, ThinkingBlock, ToolCallBlock, WebSearchBlock, WebSearchSource,
};
pub use directory_list::{DirectoryEntry, ListDirectoriesReply, ListDirectoriesRequest};
pub use environment::{EnvVar, Environment, ShellOption, UpdateEnvironmentRequest};
pub use message::{Message, MessageRole, MessageStatus, ToolResult};
pub use provider::{Model, Provider, ProviderEndpoint};
pub use provider_catalog::{CapabilityCatalogItem, ListProvidersReply, ParamCatalogItem};
pub use provider_request::{
    AddProviderEndpointRequest, CheckProviderRequest, CreateProviderRequest, DeleteProviderRequest,
    FetchModelsRequest, NewModelsRequest, RemoveProviderEndpointRequest, ResetProviderRequest,
    SetDefaultModelRequest, UpdateProviderEndpointRequest, UpdateProviderRequest,
};
pub use reply::Reply;
pub use request::Request;
pub use send_input::{
    AbortSessionRequest, BranchTarget, InputDelivery, InputDisposition, SendInputReply,
    SendInputRequest,
};
pub use server_frame::ServerFrame;
pub use session::{EndedRun, ListMessagesReply, Session, SessionControl, SessionSettings};
pub use session_event::{
    BlockDelta, QueueDelivery, QueuedInput, SessionEvent, SessionEventKind, StepStart,
    ToolCallOutput, ToolCallStart, TurnStart, WebSearchStart,
};
pub use session_request::{
    CreateSessionRequest, DeleteSessionRequest, GetDraftRequest, GetSessionSettingsRequest,
    ListMessagesRequest, ReleaseControlRequest, RenameSessionRequest, SetDraftRequest,
    SetMessageLabelRequest, SetSessionDirectoriesRequest, SetSessionLeafRequest,
    SetSessionSettingsRequest, TakeControlRequest,
};
pub use watch_frame::{
    SessionEvents, SessionFrame, SessionListFrame, SessionReset, TurnOutcome, WatchFrame,
};
pub use watch_request::{WatchRequest, WatchSessionRequest};
pub use web_provider::{
    SetWebProviderOrderRequest, UpdateWebProviderRequest, WebFunction, WebProvider, WebProviderKind,
};
pub use workspace::{CreateWorkspaceRequest, DeleteWorkspaceRequest, Workspace};
