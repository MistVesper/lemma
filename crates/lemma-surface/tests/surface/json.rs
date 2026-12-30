//! JSON a WebAssembly client exchanges with the surface.

use lemma_core::wire::Reply;
use lemma_surface::{CallReply, SurfaceInput};
use serde_json::{Error, Value, json};

use crate::host::{Host, NOW, target};
use crate::messages::{answer, session_at, snapshot, user};

#[test]
fn inputs_read_the_json_they_write() -> Result<(), Error> {
    let loaded = SurfaceInput::CallReplied(CallReply {
        ticket: 1,
        reply: Box::new(Reply::ListMessages(snapshot(
            vec![user("u1", None, "q1")],
            None,
        ))),
    });
    for (input, case) in [
        (SurfaceInput::Load, "load"),
        (SurfaceInput::Inspect(None), "inspect"),
        (SurfaceInput::WatchEnded(3), "watchEnded"),
        (SurfaceInput::Listed(session_at("a1")), "listed"),
        (SurfaceInput::TakeControl, "takeControl"),
        (loaded, "callReplied"),
    ] {
        let written = serde_json::to_value(&input)?;

        assert_eq!(written["case"], case);
        assert_eq!(serde_json::from_value::<SurfaceInput>(written)?, input);
    }
    Ok(())
}

#[test]
fn a_message_is_read_with_and_without_a_target() -> Result<(), Error> {
    let mut host = Host::idle(Vec::new());
    let mut submit = |value: Value| -> Result<usize, Error> {
        let input = serde_json::from_value(json!({ "case": "submit", "value": value }))?;
        Ok(host
            .surface
            .apply(input, NOW)
            .turns
            .map_or(0, |turns| turns.tail.len()))
    };

    assert_eq!(submit(json!({ "text": "q1" }))?, 0);
    let sent = json!({ "text": "q1", "target": serde_json::to_value(target())? });
    assert_eq!(submit(sent)?, 1);
    Ok(())
}

#[test]
fn outputs_leave_out_what_did_not_change() -> Result<(), Error> {
    let mut host = Host::idle(vec![user("u1", None, "q1"), answer("a1", "u1", "r1")]);
    host.apply(SurfaceInput::Inspect(None));

    assert_eq!(
        serde_json::to_value(&host.output)?,
        json!({
            "status": {
                "phase": { "case": "ready" },
                "control": "active",
                "edit": { "case": "available" },
                "pathCount": 1,
                "treeRevision": host.status().tree_revision,
                "lastModel": { "endpointId": "p1:openai-responses", "model": "m1" },
            },
            "effects": [],
        })
    );
    Ok(())
}

#[test]
fn a_refused_edit_writes_its_reason() -> Result<(), Error> {
    let mut host = Host::loading();
    host.regenerate("u1");

    let written = serde_json::to_value(&host.output)?;

    assert_eq!(written["rejected"], "notLoaded");
    assert_eq!(
        written["status"]["edit"],
        json!({ "case": "blocked", "value": "notLoaded" })
    );
    Ok(())
}
