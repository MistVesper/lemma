//! Downloads the models.dev registry into `models-dev/snapshot.json`, the snapshot that `build.rs`
//! bundles. A snapshot that already holds the published registry is left as it is.

use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use lemma_http::HttpTransport;
use lemma_provider::{CatalogFile, fetch_catalog};
use serde::Serialize;
use serde_json::Serializer;
use serde_json::ser::Formatter;

/// Nesting depth of the entries of `registry.providers[].models`.
const MODEL_DEPTH: usize = 5;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("models-dev/snapshot.json");
    let published = fetch_catalog(&HttpTransport::new()?)
        .await
        .map_err(|failure| failure.detail)?;
    let stored = CatalogFile::from_json(&fs::read(&path)?);
    if stored.is_ok_and(|stored| stored.registry == published.registry) {
        return Ok(());
    }
    let mut json = Vec::new();
    published.serialize(&mut Serializer::with_formatter(
        &mut json,
        LinePerEntry { depth: 0 },
    ))?;
    json.push(b'\n');
    fs::write(&path, json)?;
    Ok(())
}

/// Compact JSON that starts a line for every entry down to one model, so that Git stores small
/// deltas between snapshots.
struct LinePerEntry {
    depth: usize,
}

impl LinePerEntry {
    fn begin_entry<W: ?Sized + Write>(&self, writer: &mut W, first: bool) -> io::Result<()> {
        if !first {
            writer.write_all(b",")?;
        }
        if self.depth <= MODEL_DEPTH {
            writer.write_all(b"\n")?;
        }
        Ok(())
    }
}

impl Formatter for LinePerEntry {
    fn begin_object<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.depth += 1;
        writer.write_all(b"{")
    }

    fn end_object<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.depth -= 1;
        writer.write_all(b"}")
    }

    fn begin_object_key<W: ?Sized + Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        self.begin_entry(writer, first)
    }

    fn begin_array<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.depth += 1;
        writer.write_all(b"[")
    }

    fn end_array<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.depth -= 1;
        writer.write_all(b"]")
    }

    fn begin_array_value<W: ?Sized + Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        self.begin_entry(writer, first)
    }
}
