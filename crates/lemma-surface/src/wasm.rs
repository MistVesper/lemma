use std::cell::RefCell;
use std::collections::HashMap;

use lemma_core::wire::SessionListFrame;
use serde::{Deserialize, Serialize};

use crate::session_list::SessionList;
use crate::session_surface::SessionSurface;
use crate::surface_function::SurfaceFunction;
use crate::surface_input::SurfaceInput;

thread_local! {
    static INSTANCE: RefCell<Instance> = RefCell::new(Instance {
        input: Vec::new(),
        output: Vec::new(),
        surfaces: HashMap::new(),
        lists: HashMap::new(),
        next_id: 1,
    });
}

/// What the exports of the module share.
///
/// JavaScript writes the JSON an export reads where [`reserve`] points, and reads the JSON it
/// answers where [`output`] points. Exports that answer JSON return its length, or 0 when the
/// input does not parse or no surface or list has the given id. Every call can grow the memory, which
/// detaches the buffers JavaScript took from it before.
struct Instance {
    input: Vec<u8>,
    output: Vec<u8>,
    surfaces: HashMap<u32, SessionSurface>,
    lists: HashMap<u32, SessionList>,
    /// Id of the next surface or list.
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
        let id = instance.take_id();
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

/// Creates an empty session list and returns its id.
// SAFETY: no other item linked into the module exports this name.
#[unsafe(no_mangle)]
pub extern "C" fn create_list() -> u32 {
    INSTANCE.with_borrow_mut(|instance| {
        let id = instance.take_id();
        instance.lists.insert(id, SessionList::new());
        id
    })
}

/// Drops session list `id`.
// SAFETY: no other item linked into the module exports this name.
#[unsafe(no_mangle)]
pub extern "C" fn destroy_list(id: u32) {
    INSTANCE.with_borrow_mut(|instance| instance.lists.remove(&id));
}

/// Applies the frame in the input to session list `id` and answers its rows.
// SAFETY: no other item linked into the module exports this name.
#[unsafe(no_mangle)]
pub extern "C" fn apply_list(id: u32) -> usize {
    INSTANCE.with_borrow_mut(|instance| {
        let Some(list) = instance.lists.get_mut(&id) else {
            return 0;
        };
        let Ok(frame) = serde_json::from_slice::<SessionListFrame>(&instance.input) else {
            return 0;
        };
        let rows = list.apply(frame);
        instance.answer(&rows)
    })
}

/// Makes the session whose id is the input the open one of session list `id`, or none for
/// `null`, and answers the rows of the list.
// SAFETY: no other item linked into the module exports this name.
#[unsafe(no_mangle)]
pub extern "C" fn select_list(id: u32) -> usize {
    INSTANCE.with_borrow_mut(|instance| {
        let Some(list) = instance.lists.get_mut(&id) else {
            return 0;
        };
        let Ok(open_session_id) = serde_json::from_slice(&instance.input) else {
            return 0;
        };
        let rows = list.select(open_session_id);
        instance.answer(&rows)
    })
}

/// Answers the result of the [`SurfaceFunction`] in the input.
// SAFETY: no other item linked into the module exports this name.
#[unsafe(no_mangle)]
pub extern "C" fn evaluate() -> usize {
    INSTANCE.with_borrow_mut(|instance| {
        let Ok(function) = serde_json::from_slice::<SurfaceFunction>(&instance.input) else {
            return 0;
        };
        let result = function.evaluate();
        instance.answer(&result)
    })
}

/// What [`apply`] reads.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TimedInput {
    input: SurfaceInput,
    now_ms: i64,
}

impl Instance {
    fn take_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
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
