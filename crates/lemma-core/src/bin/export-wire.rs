//! Exports the wire contracts as TypeScript, replacing the directory given as the only argument.
//! `npm run gen:wire` in `web/` runs it.

use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;

use lemma_core::wire::{ClientFrame, Request, ServerFrame, WatchRequest};
use ts_rs::{Config, TS};

fn main() -> Result<(), Box<dyn Error>> {
    let out_dir = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("usage: export-wire <output directory>")?;
    if out_dir.exists() {
        fs::remove_dir_all(&out_dir)?;
    }
    let config = Config::new().with_large_int("number").with_out_dir(out_dir);
    ClientFrame::export_all(&config)?;
    Request::export_all(&config)?;
    WatchRequest::export_all(&config)?;
    ServerFrame::export_all(&config)?;
    Ok(())
}
