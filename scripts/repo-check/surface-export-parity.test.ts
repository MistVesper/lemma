import assert from "node:assert/strict";
import test from "node:test";

import {
    SURFACE_FUNCTION_FILE,
    UNIFFI_SURFACE_FILE,
    checkSurfaceExportParity,
} from "./surface-export-parity.ts";

const MATCHING_SURFACE = `
pub enum SurfaceFunction {
    /// Picks a model.
    PickModel { providers: Vec<Provider> },
    /// Reconnect delay.
    ReconnectDelayMs { attempt: i32 },
}

pub enum SurfaceFunctionResult {
    PickModel(Option<ModelChoice>),
    ReconnectDelayMs(i64),
}
`;

const MATCHING_UNIFFI = `
#[derive(Debug, uniffi::Object)]
pub struct SessionSurface;

#[uniffi::export]
impl SessionSurface {
    pub fn apply(&self) {}
}

#[must_use]
#[expect(clippy::needless_pass_by_value, reason = "UniFFI lifts by value")]
#[uniffi::export]
pub fn pick_model() {}

#[uniffi::export]
#[must_use]
pub fn reconnect_delay_ms(attempt: i32) -> i64 {
    0
}
`;

void test("checkSurfaceExportParity accepts matching WASM and UniFFI stateless exports", () => {
    const problems: string[] = [];
    checkSurfaceExportParity(MATCHING_SURFACE, MATCHING_UNIFFI, problems);
    assert.deepEqual(problems, []);
});

void test("checkSurfaceExportParity reports functions missing from UniFFI", () => {
    const problems: string[] = [];
    const surface = `
pub enum SurfaceFunction {
    PickModel { a: i32 },
    TurnParams { b: i32 },
}
pub enum SurfaceFunctionResult {
    PickModel(i32),
    TurnParams(i32),
}
`;
    const uniffi = `
#[uniffi::export]
pub fn pick_model() {}
`;
    checkSurfaceExportParity(surface, uniffi, problems);
    assert.deepEqual(problems, [
        `${UNIFFI_SURFACE_FILE}: missing #[uniffi::export] function turn_params declared in ${SURFACE_FUNCTION_FILE}`,
    ]);
});

void test("checkSurfaceExportParity reports functions missing from SurfaceFunction", () => {
    const problems: string[] = [];
    const surface = `
pub enum SurfaceFunction {
    PickModel { a: i32 },
}
pub enum SurfaceFunctionResult {
    PickModel(i32),
}
`;
    checkSurfaceExportParity(surface, MATCHING_UNIFFI, problems);
    assert.deepEqual(problems, [
        `${SURFACE_FUNCTION_FILE}: missing SurfaceFunction variant for #[uniffi::export] function reconnect_delay_ms in ${UNIFFI_SURFACE_FILE}`,
    ]);
});

void test("checkSurfaceExportParity reports SurfaceFunction and SurfaceFunctionResult drift", () => {
    const problems: string[] = [];
    const surface = `
pub enum SurfaceFunction {
    PickModel { a: i32 },
    ReconnectDelayMs { attempt: i32 },
}
pub enum SurfaceFunctionResult {
    PickModel(i32),
    ExtraResult(bool),
}
`;
    checkSurfaceExportParity(surface, MATCHING_UNIFFI, problems);
    assert.deepEqual(problems, [
        `${SURFACE_FUNCTION_FILE}: SurfaceFunction::ReconnectDelayMs has no matching SurfaceFunctionResult variant`,
        `${SURFACE_FUNCTION_FILE}: SurfaceFunctionResult::ExtraResult has no matching SurfaceFunction variant`,
    ]);
});

void test("checkSurfaceExportParity reports missing enum declarations", () => {
    const problems: string[] = [];
    checkSurfaceExportParity("pub struct Other;", MATCHING_UNIFFI, problems);
    assert.deepEqual(problems, [
        `${SURFACE_FUNCTION_FILE}: missing or empty pub enum SurfaceFunction`,
    ]);
});
