import assert from "node:assert/strict";
import test from "node:test";

import { checkOwnership } from "./check-ownership.ts";
import type { DefinitionSources } from "./check-ownership.ts";
import { parseCatalog } from "./feature-catalog.ts";

const SOURCES: DefinitionSources = {
    request: `/// A call.
pub enum Request {
    /// Reads a draft, unlike [\`Request::SendInput\`].
    GetDraft(GetDraftRequest),
    #[serde(rename = "sendInput")]
    SendInput(SendInputRequest),
}

pub struct GetDraftRequest {
    pub session_id: String,
}
`,
    watchRequest: "pub enum WatchRequest {\n    WatchSessions,\n}\n",
    surfaceInput: `pub enum SurfaceInput {
    Load,
    Stop,
    Listed(Session),
    Close,
    CallReplied(CallReply),
    CallFailed(EffectFailure),
    FrameArrived(WatchBatch),
    WatchEnded(i32),
    WatchFailed(EffectFailure),
    RetryElapsed(i32),
}
`,
    surfaceCrate: [
        `self.outbox.send(Request::SendInput(request));
// Request::GetDraft is sent by the client.
let watch = WatchRequest::WatchSessions;
#[cfg(test)]
mod tests {
    let call = Request::GetDraft(request);
}
`,
    ],
    toolCrate: [
        `fn spec(&self) -> ToolSpec {
    ToolSpec {
        name: "shell".to_string(),
        description: "Runs a command.".to_string(),
    }
}
#[cfg(test)]
mod tests {
    let spec = ToolSpec { name: "fake".to_owned(), description: String::new() };
}
`,
    ],
};

function problemsOf(
    uses: string[],
    changes: Partial<DefinitionSources> = {},
): string[] {
    const features = parseCatalog(
        `turn.b: { title: T, zh: 标题, uses: [${uses.join(", ")}], web: yes, android: yes }`,
    );
    return checkOwnership(features, { ...SOURCES, ...changes });
}

const ALL_USES = [
    "wire.GetDraft",
    "wire.WatchSessions",
    "surface.Stop",
    "tool.shell",
];

void test("checkOwnership accepts a catalog that uses every client request, user input, and tool", () => {
    assert.deepEqual(problemsOf(ALL_USES), []);
    assert.deepEqual(problemsOf([...ALL_USES, "wire.SendInput"]), []);
});

void test("checkOwnership reports each definition no feature uses", () => {
    for (const missing of ALL_USES) {
        assert.deepEqual(
            problemsOf(ALL_USES.filter((use) => use !== missing)),
            [`${missing}: no feature lists it in uses`],
        );
    }
});

void test("checkOwnership reports uses that name nothing in the sources", () => {
    for (const unknown of [
        "wire.Stop",
        "wire.Missing",
        "surface.Missing",
        "surface.Load",
        "tool.fake",
    ]) {
        assert.deepEqual(problemsOf([...ALL_USES, unknown]), [
            `turn.b: ${unknown} is not a request, user input, or tool in crates/`,
        ]);
    }
});

void test("checkOwnership reports a renamed lifecycle input", () => {
    const problems = problemsOf(ALL_USES, {
        surfaceInput: SOURCES.surfaceInput.replace("    Load,", "    Open,"),
    });
    assert.equal(problems.length, 2);
    assert.match(problems[0] ?? "", /^SurfaceInput has no Load/u);
    assert.equal(problems[1], "surface.Open: no feature lists it in uses");
});

void test("checkOwnership fails when a definition cannot be read", () => {
    assert.throws(
        () => problemsOf(ALL_USES, { request: "pub enum Call {\n}\n" }),
        /pub enum Request not found/u,
    );
    assert.throws(
        () =>
            problemsOf(ALL_USES, {
                toolCrate: ["ToolSpec {\n    name: NAME.to_owned(),\n}"],
            }),
        /must be a string literal: NAME\.to_owned\(\)/u,
    );
});
