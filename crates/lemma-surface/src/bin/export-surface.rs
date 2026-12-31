//! Exports the contracts of the session surface, the session list, and the request parameters as
//! TypeScript, replacing the directory given as the only argument. `npm run gen:wire` in `web/`
//! runs it.

use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;

use lemma_core::{ModelCapabilityBadge, ParamControl, ParamState};
use lemma_surface::{
    ListedSession, ModelChoice, SurfaceFunction, SurfaceFunctionResult, SurfaceInput,
    SurfaceOutput, TreeRow,
};
use ts_rs::{Config, TS};

fn main() -> Result<(), Box<dyn Error>> {
    let out_dir = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("usage: export-surface <output directory>")?;
    if out_dir.exists() {
        fs::remove_dir_all(&out_dir)?;
    }
    let config = Config::new().with_large_int("number").with_out_dir(out_dir);
    SurfaceInput::export_all(&config)?;
    SurfaceOutput::export_all(&config)?;
    TreeRow::export_all(&config)?;
    ModelChoice::export_all(&config)?;
    ListedSession::export_all(&config)?;
    ParamControl::export_all(&config)?;
    ParamState::export_all(&config)?;
    ModelCapabilityBadge::export_all(&config)?;
    SurfaceFunction::export_all(&config)?;
    SurfaceFunctionResult::export_all(&config)?;
    Ok(())
}
