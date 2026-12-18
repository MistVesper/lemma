//! Build script: compiles the proto contracts into buffa message types and
//! publishes their descriptor set as `DEP_LEMMA_PROTO_DESCRIPTOR_SET` for the
//! Connect service stubs that `lemma-engine` generates.

use std::env;
use std::error::Error;
use std::path::PathBuf;
use std::process::Command;

const PROTO_ROOT: &str = "../../proto";
const PROTO_FILES: [&str; 4] = [
    "../../proto/lemma/v1/errors.proto",
    "../../proto/lemma/v1/provider.proto",
    "../../proto/lemma/v1/session.proto",
    "../../proto/lemma/v1/agent.proto",
];

fn main() -> Result<(), Box<dyn Error>> {
    buffa_build::Config::new()
        .files(&PROTO_FILES)
        .includes(&[PROTO_ROOT])
        .generate_json(true)
        .include_file("_buffa.rs")
        .compile()?;
    let descriptor_set = PathBuf::from(env::var("OUT_DIR")?).join("lemma.binpb");
    let protoc = env::var_os("PROTOC").unwrap_or_else(|| "protoc".into());
    let output = Command::new(protoc)
        .arg("--include_imports")
        .arg("--include_source_info")
        .arg(format!("--proto_path={PROTO_ROOT}"))
        .arg(format!("--descriptor_set_out={}", descriptor_set.display()))
        .args(PROTO_FILES)
        .output()?;
    if !output.status.success() {
        return Err(format!("protoc failed: {}", String::from_utf8_lossy(&output.stderr)).into());
    }
    println!("cargo:descriptor_set={}", descriptor_set.display());
    Ok(())
}
