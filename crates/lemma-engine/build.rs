//! Build script: generates the Connect service stubs for every service in
//! `lemma-proto`'s descriptor set, resolving message types to `lemma_proto`.

use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;

use buffa_codegen::generated::descriptor::FileDescriptorSet;
use connectrpc_codegen::codegen::{self, Options};

fn main() -> Result<(), Box<dyn Error>> {
    let descriptor_set = env::var("DEP_LEMMA_PROTO_DESCRIPTOR_SET")?;
    println!("cargo:rerun-if-changed={descriptor_set}");
    let bytes = fs::read(&descriptor_set)?;
    let set =
        buffa_codegen::tooling_decode_options()?.decode_from_slice::<FileDescriptorSet>(&bytes)?;
    let service_files: Vec<String> = set
        .file
        .iter()
        .filter(|file| !file.service.is_empty())
        .filter_map(|file| file.name.clone())
        .collect();
    let mut options = Options::default();
    options.buffa.file_per_package = true;
    options.buffa.extern_paths.push((
        ".lemma.v1".to_owned(),
        "::lemma_proto::lemma::v1".to_owned(),
    ));
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    for file in codegen::generate_services(&set.file, &service_files, &options)? {
        fs::write(out_dir.join(&file.name), file.content)?;
    }
    Ok(())
}
