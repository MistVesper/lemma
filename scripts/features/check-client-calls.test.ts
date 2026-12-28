import assert from "node:assert/strict";
import test from "node:test";

import { checkClientCalls } from "./check-client-calls.ts";
import type { ClientSources } from "./check-client-calls.ts";
import { parseCatalog } from "./feature-catalog.ts";

const SOURCES: ClientSources = {
    web: [
        `const url = "https://example.com"; send("submit", text, target);
apply({ case: "stop" });
apply({
    case: "setLabel",
    value: { messageId, label },
});`,
        `const draft = await sessionClient.getDraft({ sessionId });
for await (const frame of sessionClient.watchSessions(signal)) {}`,
    ],
    androidUi: [
        `session.apply(SurfaceInput.Submit(submit))
openSession?.apply(SurfaceInput.Stop)
openSession?.apply(SurfaceInput.SetLabel(LabelInput(messageId, label)))`,
        `api.getDraft(sessionId)
api.watchSessions().collect { frame -> show(frame) }`,
    ],
    androidApi: [
        `call(Request.GetDraft(GetDraftRequest(sessionId)))
openWatch { engine.watchSessions() }`,
    ],
};
const ALL_USES =
    "surface.Submit, surface.Stop, surface.SetLabel, wire.GetDraft, wire.WatchSessions, tool.shell";

function problemsOf(
    entry: string,
    changes: Partial<ClientSources> = {},
): string[] {
    return checkClientCalls(
        parseCatalog(`turn.b: { title: T, zh: 标题, ${entry} }`),
        { ...SOURCES, ...changes },
    );
}

void test("checkClientCalls finds every call form of both clients", () => {
    assert.deepEqual(
        problemsOf(`uses: [${ALL_USES}], web: yes, android: yes`),
        [],
    );
});

void test("checkClientCalls reports a yes without a call", () => {
    assert.deepEqual(
        problemsOf(
            "uses: [surface.Steer, wire.SetDraft], web: yes, android: yes",
        ),
        [
            "turn.b: web is yes, but web never calls surface.Steer",
            "turn.b: web is yes, but web never calls wire.SetDraft",
            "turn.b: android is yes, but android never calls surface.Steer",
            "turn.b: android is yes, but android never calls wire.SetDraft",
        ],
    );
});

void test("checkClientCalls ignores comments, type tests, and effect results", () => {
    const uses = "uses: [surface.Steer, wire.NewModels]";
    assert.equal(
        problemsOf(`${uses}, web: yes, android: { gap: 1 }`, {
            web: [
                `// send("steer", text) and providerClient.newModels(request)
/* apply({ case: "steer" }) */
const input = { case: "steer" };`,
            ],
        }).length,
        2,
    );
    assert.equal(
        problemsOf(`${uses}, web: { gap: 1 }, android: yes`, {
            androidUi: [
                `if (input is SurfaceInput.Steer) detail = null
reduce(SurfaceInput.Steer(submit), effects)
api.newModels(ids)`,
            ],
            androidApi: ["this is Request.NewModels"],
        }).length,
        2,
    );
});

void test("checkClientCalls requires an Android request in both the interface and UniffiLemmaApi", () => {
    const entry = "uses: [wire.GetDraft], web: yes, android: yes";
    const expected = [
        "turn.b: android is yes, but android never calls wire.GetDraft",
    ];
    assert.deepEqual(problemsOf(entry, { androidUi: [] }), expected);
    assert.deepEqual(problemsOf(entry, { androidApi: [] }), expected);
});

void test("checkClientCalls reports a gap once the client makes every call", () => {
    assert.deepEqual(
        problemsOf(
            "uses: [surface.Stop, wire.GetDraft], web: { gap: 1 }, android: { gap: 2 }",
        ),
        [
            "turn.b: web is a gap, but web calls surface.Stop, wire.GetDraft",
            "turn.b: android is a gap, but android calls surface.Stop, wire.GetDraft",
        ],
    );
    assert.deepEqual(
        problemsOf(
            "uses: [surface.Stop, wire.SetDraft], web: { gap: 1 }, android: { gap: 2 }",
        ),
        [],
    );
});

void test("checkClientCalls accepts a gap without client calls and any na", () => {
    for (const entry of [
        "web: yes, android: { gap: 232 }",
        "uses: [tool.shell], web: yes, android: { gap: 232 }",
        "uses: [surface.Stop], web: { na: Reason }, android: yes",
        "uses: [surface.Steer], web: { na: Reason }, android: { na: Reason }",
    ]) {
        assert.deepEqual(problemsOf(entry), [], entry);
    }
});
