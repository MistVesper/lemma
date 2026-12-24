use std::cell::RefCell;
use std::collections::HashMap;

use lemma_core::wire::{Provider, SessionStatus};
use lemma_core::{
    ApiFormat, ModelCapabilities, ParamControl, ParamSpec, ParamState, WebSearchMode,
};
use serde::{Deserialize, Serialize};

use crate::model_choice::{self, ModelChoice};
use crate::reconnect_delay;
use crate::session_surface::SessionSurface;
use crate::status_update;
use crate::surface_input::SurfaceInput;

thread_local! {
    static INSTANCE: RefCell<Instance> = RefCell::new(Instance {
        input: Vec::new(),
        output: Vec::new(),
        surfaces: HashMap::new(),
        next_id: 1,
    });
}

/// What the exports of the module share.
///
/// JavaScript writes the JSON an export reads where [`reserve`] points, and reads the JSON it
/// answers where [`output`] points. Exports that answer JSON return its length, or 0 when the
/// input does not parse or no surface has the given id. Every call can grow the memory, which
/// detaches the buffers JavaScript took from it before.
struct Instance {
    input: Vec<u8>,
    output: Vec<u8>,
    surfaces: HashMap<u32, SessionSurface>,
    next_id: u32,
}

/// Makes the input `len` bytes long and returns where they start.
// SAFETY: no other item linked into the module exports this name.
#[unsafe(no_mangle)]
pub extern "C" fn reserve(len: usize) -> *mut u8 {
    INSTANCE.with_borrow_mut(|instance| {
        instance.input.resize(len, 0);
        instance.input.as_mut_ptr()
    })
}

/// Where the last answer starts.
// SAFETY: no other item linked into the module exports this name.
#[unsafe(no_mangle)]
pub extern "C" fn output() -> *const u8 {
    INSTANCE.with_borrow(|instance| instance.output.as_ptr())
}

/// Creates the surface of the session whose id is the input and returns the id of the surface,
/// or 0 when the input is not a JSON string.
// SAFETY: no other item linked into the module exports this name.
#[unsafe(no_mangle)]
pub extern "C" fn create() -> u32 {
    INSTANCE.with_borrow_mut(|instance| {
        let Ok(session_id) = serde_json::from_slice(&instance.input) else {
            return 0;
        };
        let id = instance.next_id;
        instance.next_id += 1;
        instance
            .surfaces
            .insert(id, SessionSurface::new(session_id));
        id
    })
}

/// Drops surface `id`.
// SAFETY: no other item linked into the module exports this name.
#[unsafe(no_mangle)]
pub extern "C" fn destroy(id: u32) {
    INSTANCE.with_borrow_mut(|instance| instance.surfaces.remove(&id));
}

/// Applies the [`TimedInput`] in the input to surface `id` and answers its output.
// SAFETY: no other item linked into the module exports this name.
#[unsafe(no_mangle)]
pub extern "C" fn apply(id: u32) -> usize {
    INSTANCE.with_borrow_mut(|instance| {
        let Some(surface) = instance.surfaces.get_mut(&id) else {
            return 0;
        };
        let Ok(TimedInput { input, now_ms }) = serde_json::from_slice(&instance.input) else {
            return 0;
        };
        let output = surface.apply(input, now_ms);
        instance.answer(&output)
    })
}

/// Answers the rows of the session tree of surface `id`.
// SAFETY: no other item linked into the module exports this name.
#[unsafe(no_mangle)]
pub extern "C" fn tree(id: u32) -> usize {
    INSTANCE.with_borrow_mut(|instance| {
        let Some(surface) = instance.surfaces.get(&id) else {
            return 0;
        };
        let rows = surface.tree();
        instance.answer(&rows)
    })
}

/// Answers the result of the [`Function`] in the input.
// SAFETY: no other item linked into the module exports this name.
#[unsafe(no_mangle)]
pub extern "C" fn evaluate() -> usize {
    INSTANCE.with_borrow_mut(|instance| {
        let Ok(function) = serde_json::from_slice(&instance.input) else {
            return 0;
        };
        instance.evaluate(function)
    })
}

/// What [`apply`] reads.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TimedInput {
    input: SurfaceInput,
    now_ms: i64,
}

/// A stateless function with its arguments.
#[derive(Deserialize)]
#[serde(
    tag = "method",
    content = "params",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Function {
    PickModel {
        providers: Vec<Provider>,
        last_used: Option<ModelChoice>,
        stored: Option<ModelChoice>,
    },
    ReconnectDelayMs {
        attempt: i32,
    },
    StatusUpdateApplies {
        existing_updated_at: Option<i64>,
        incoming: SessionStatus,
    },
    OffersBuiltinWebSearch {
        api_format: ApiFormat,
        capabilities: ModelCapabilities,
        specs: Vec<ParamSpec>,
    },
    WebSearchModeFor {
        chosen: Option<WebSearchMode>,
        api_format: ApiFormat,
        capabilities: ModelCapabilities,
        specs: Vec<ParamSpec>,
    },
    ParamControls {
        api_format: ApiFormat,
        specs: Vec<ParamSpec>,
        stored: HashMap<String, ParamState>,
    },
    TurnParams {
        controls: Vec<ParamControl>,
        web_search_mode: WebSearchMode,
    },
}

impl Instance {
    fn evaluate(&mut self, function: Function) -> usize {
        match function {
            Function::PickModel {
                providers,
                last_used,
                stored,
            } => {
                let choice =
                    model_choice::pick_model(&providers, last_used.as_ref(), stored.as_ref());
                self.answer(&choice)
            }
            Function::ReconnectDelayMs { attempt } => {
                self.answer(&reconnect_delay::reconnect_delay_ms(attempt))
            }
            Function::StatusUpdateApplies {
                existing_updated_at,
                incoming,
            } => {
                let applies = status_update::status_update_applies(existing_updated_at, &incoming);
                self.answer(&applies)
            }
            Function::OffersBuiltinWebSearch {
                api_format,
                capabilities,
                specs,
            } => {
                let offers =
                    lemma_core::offers_builtin_web_search(api_format, capabilities, &specs);
                self.answer(&offers)
            }
            Function::WebSearchModeFor {
                chosen,
                api_format,
                capabilities,
                specs,
            } => {
                let mode =
                    lemma_core::web_search_mode_for(chosen, api_format, capabilities, &specs);
                self.answer(&mode)
            }
            Function::ParamControls {
                api_format,
                specs,
                stored,
            } => self.answer(&lemma_core::param_controls(api_format, &specs, &stored)),
            Function::TurnParams {
                controls,
                web_search_mode,
            } => self.answer(&lemma_core::turn_params(&controls, web_search_mode)),
        }
    }

    /// Replaces the output with the JSON of `value` and returns its length.
    fn answer(&mut self, value: &impl Serialize) -> usize {
        self.output.clear();
        match serde_json::to_writer(&mut self.output, value) {
            Ok(()) => self.output.len(),
            Err(_) => 0,
        }
    }
}
