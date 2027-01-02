//! View state of the open session and the session list, shared by the web, desktop, and Android
//! clients.
//!
//! [`SessionSurface`] turns user actions, engine replies, and watch frames into what a client
//! draws and the [`SurfaceEffect`]s it performs, and [`SessionList`] turns the frames of the
//! session list into its rows. The crate does no I/O and reads no clock: the client passes the
//! current time, performs every effect, and reports the result under the ticket of that effect.

mod activity;
mod block_text;
mod call_answer;
mod client_failure;
mod code_language;
mod composer_control;
mod dock_view;
mod edit_availability;
mod failure_action;
mod input_rejection;
mod inspection;
mod listed_session;
mod live_tail;
mod message_tree;
mod model_choice;
mod model_vendor;
mod outbox;
mod question;
mod reconnect_delay;
mod rewind;
mod run;
mod session_list;
mod session_surface;
mod step_detail;
mod step_id;
mod step_summary;
mod step_view;
mod streamed_output;
mod streaming_step;
mod surface_effect;
mod surface_function;
mod surface_input;
mod surface_output;
mod surface_status;
mod tool_argument;
mod tool_output;
mod touched;
mod transcript;
mod tree_row;
mod tree_rows;
mod turn_list;
mod turn_projection;
mod turn_steps;
mod turn_view;
mod web_output;

#[cfg(all(test, feature = "ts"))]
mod ts_export;
#[cfg(target_arch = "wasm32")]
mod wasm;

pub use client_failure::ClientFailure;
pub use composer_control::ComposerControl;
pub use dock_view::{DockView, FailedTurn};
pub use edit_availability::EditAvailability;
pub use failure_action::FailureAction;
pub use input_rejection::InputRejection;
pub use listed_session::{ListedSession, SessionMarker};
pub use model_choice::{ModelChoice, pick_model};
pub use model_vendor::{ResolvedVendor, resolve_model_vendor, resolve_provider_vendor};
pub use reconnect_delay::reconnect_delay_ms;
pub use session_list::SessionList;
pub use session_surface::SessionSurface;
pub use step_detail::{CodeDetail, DetailPatch, StepDetail, WebDetail};
pub use step_summary::{StepSummary, ThinkingSummary, ToolAction};
pub use step_view::{StepLabel, StepState, StepView};
pub use surface_effect::{CallEffect, RetryEffect, SurfaceEffect, WatchEffect};
pub use surface_function::{SurfaceFunction, SurfaceFunctionResult};
pub use surface_input::{
    CallReply, EffectFailure, LabelInput, RegenerateInput, RewindInput, SubmitInput, SurfaceInput,
    TurnTarget, WatchBatch,
};
pub use surface_output::{SurfaceOutput, TurnUpdate};
pub use surface_status::{RunView, SurfacePhase, SurfaceStatus};
pub use tree_row::{TreeRail, TreeRow, TreeRowKind, TreeTitle};
pub use turn_view::{ReplyView, TurnState, TurnView};

#[cfg(feature = "uniffi")]
uniffi::setup_scaffolding!();
