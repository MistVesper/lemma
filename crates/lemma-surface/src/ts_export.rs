use std::env;
use std::error::Error;
use std::fs;
use std::process;

use ts_rs::{Config, TS};

use crate::{
    ListedSession, ModelChoice, SurfaceFunction, SurfaceFunctionResult, SurfaceInput,
    SurfaceOutput, TreeRow,
};

#[test]
fn the_types_of_the_surface_export_as_typescript() -> Result<(), Box<dyn Error>> {
    let out_dir = env::temp_dir().join(format!("lemma-surface-ts-{}", process::id()));
    let config = Config::new()
        .with_large_int("number")
        .with_out_dir(out_dir.clone());

    SurfaceInput::export_all(&config)?;
    SurfaceOutput::export_all(&config)?;
    TreeRow::export_all(&config)?;
    ModelChoice::export_all(&config)?;
    ListedSession::export_all(&config)?;
    SurfaceFunction::export_all(&config)?;
    SurfaceFunctionResult::export_all(&config)?;

    let exported = |name: &str| fs::read_to_string(out_dir.join(format!("{name}.ts")));
    let input = exported("SurfaceInput")?;
    let turn = exported("TurnView")?;
    let status = exported("SurfaceStatus")?;
    let output = exported("SurfaceOutput")?;
    let edit = exported("EditAvailability")?;
    let rejection = exported("InputRejection")?;
    let usage = exported("Usage")?;
    let row = exported("TreeRow")?;
    let choice = exported("ModelChoice")?;
    let listed = exported("ListedSession")?;
    let function = exported("SurfaceFunction")?;
    let function_result = exported("SurfaceFunctionResult")?;
    fs::remove_dir_all(&out_dir)?;
    for (declaration, expected) in [
        (&input, r#"{ "case": "inspect", "value": string | null }"#),
        (&turn, "questionId?: string"),
        (&turn, "askedAt: number"),
        (&turn, "usage?: Usage"),
        (&status, "contextTokens?: number"),
        (&status, "edit: EditAvailability"),
        (&output, "rejected?: InputRejection"),
        (&edit, r#"{ "case": "available" }"#),
        (&edit, r#"{ "case": "blocked", "value": InputRejection }"#),
        (&rejection, r#""notInControl""#),
        (&status, "totalUsage?: Usage"),
        (&usage, "input: number"),
        (&usage, "cache_read?: number"),
        (&row, "rails: Array<TreeRail>"),
        (&choice, "endpointId: string"),
        (&listed, "marker?: SessionMarker"),
        (&function, r#""method": "pickModel""#),
        (&function, "lastUsed: ModelChoice | null"),
        (&function, "apiFormat: ApiFormat"),
        (&function, "webSearchMode: WebSearchMode"),
        (&function, "nextSpec: ParamSpec | null"),
        (
            &function_result,
            r#"{ "case": "pickModel", "value": ModelChoice | null }"#,
        ),
        (
            &function_result,
            r#"{ "case": "paramControls", "value": Array<ParamControl> }"#,
        ),
        (
            &function_result,
            r#"{ "case": "turnParams", "value": TurnParams }"#,
        ),
        (
            &function_result,
            r#"{ "case": "withModelParam", "value": Array<ParamSpec> }"#,
        ),
        (
            &function_result,
            r#"{ "case": "resolveModelVendor", "value": ResolvedVendor | null }"#,
        ),
        (
            &function_result,
            r#"{ "case": "resolveProviderVendor", "value": KnownVendor | null }"#,
        ),
    ] {
        assert!(
            declaration.contains(expected),
            "{expected} missing in {declaration}"
        );
    }
    Ok(())
}
