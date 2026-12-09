//! Build script: compiles the proto contracts into Connect bindings.

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    connectrpc_build::Config::new()
        .files(&[
            "../../../proto/lemma/v1/errors.proto",
            "../../../proto/lemma/v1/anthropic.proto",
            "../../../proto/lemma/v1/gemini.proto",
            "../../../proto/lemma/v1/openai_chat.proto",
            "../../../proto/lemma/v1/openai_responses.proto",
            "../../../proto/lemma/v1/provider.proto",
            "../../../proto/lemma/v1/session.proto",
            "../../../proto/lemma/v1/agent.proto",
        ])
        .includes(&["../../../proto"])
        .include_file("_connectrpc.rs")
        .compile()?;
    Ok(())
}
