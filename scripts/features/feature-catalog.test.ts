import assert from "node:assert/strict";
import test from "node:test";

import { parseCatalog } from "./feature-catalog.ts";

void test("parseCatalog reads every status form and defaults desktop to web", () => {
    const features = parseCatalog(`
turn.web-search-mode: { title: Choose, web: yes, android: { gap: 232 } }
app.engine-failure: { title: Explain, uses: [wire.GetDraft, surface.Stop, tool.read_file], web: { na: Served by the daemon }, desktop: yes, android: yes }
`);
    assert.deepEqual(features, [
        {
            id: "turn.web-search-mode",
            title: "Choose",
            uses: [],
            status: {
                web: { kind: "yes" },
                desktop: { kind: "yes" },
                android: { kind: "gap", issue: 232 },
            },
        },
        {
            id: "app.engine-failure",
            title: "Explain",
            uses: ["wire.GetDraft", "surface.Stop", "tool.read_file"],
            status: {
                web: { kind: "na", reason: "Served by the daemon" },
                desktop: { kind: "yes" },
                android: { kind: "yes" },
            },
        },
    ]);
});

void test("parseCatalog rejects ids outside <domain>.<name> kebab-case", () => {
    for (const id of [
        "turn",
        "Turn.send",
        "turn.sendNow",
        "turn.send_now",
        "turn.send.now",
        "turn.-send",
        "turn.",
    ]) {
        assert.throws(
            () => parseCatalog(`"${id}": { title: T, web: yes, android: yes }`),
            /id must be <domain>\.<name>/u,
            id,
        );
    }
});

void test("parseCatalog rejects missing, blank, and unknown fields", () => {
    const cases: [string, RegExp][] = [
        ["{ web: yes, android: yes }", /a\.b: title must be/u],
        ['{ title: " ", web: yes, android: yes }', /a\.b: title must be/u],
        ["{ title: T, android: yes }", /a\.b: web must be/u],
        ["{ title: T, web: yes }", /a\.b: android must be/u],
        [
            "{ title: T, web: yes, android: yes, ios: yes }",
            /a\.b: unknown key ios/u,
        ],
        ["yes", /a\.b: entry must be a mapping/u],
    ];
    for (const [entry, problem] of cases) {
        assert.throws(() => parseCatalog(`a.b: ${entry}`), problem, entry);
    }
    assert.throws(() => parseCatalog("[]"), /root must be a YAML mapping/u);
    assert.throws(
        () =>
            parseCatalog(
                "a.b: { title: T, web: yes, android: yes }\na.b: { title: T, web: yes, android: yes }",
            ),
        /unique/u,
    );
});

void test("parseCatalog rejects every other status value", () => {
    for (const status of [
        "true",
        "no",
        "{ gap: 0 }",
        "{ gap: -1 }",
        "{ gap: 1.5 }",
        '{ gap: "232" }',
        "{ na: '' }",
        "{ na: 1 }",
        "{ gap: 1, na: Reason }",
        "{}",
    ]) {
        assert.throws(
            () =>
                parseCatalog(`a.b: { title: T, web: yes, android: ${status} }`),
            /a\.b: android must be yes, \{ gap/u,
            status,
        );
    }
});

void test("parseCatalog reads yes as text and rejects the boolean of YAML 1.1", () => {
    const entry = "a.b: { title: T, web: yes, android: yes }";
    assert.equal(parseCatalog(entry)[0]?.status.web.kind, "yes");
    assert.throws(
        () => parseCatalog(`%YAML 1.1\n---\n${entry}`),
        /a\.b: web must be yes/u,
    );
});

void test("parseCatalog rejects a desktop status equal to web", () => {
    for (const status of ["yes", "{ gap: 7 }", "{ na: Reason }"]) {
        assert.throws(
            () =>
                parseCatalog(
                    `a.b: { title: T, web: ${status}, desktop: ${status}, android: yes }`,
                ),
            /a\.b: desktop repeats web/u,
            status,
        );
    }
    const [feature] = parseCatalog(
        "a.b: { title: T, web: { gap: 7 }, desktop: { gap: 8 }, android: yes }",
    );
    assert.deepEqual(feature?.status.desktop, { kind: "gap", issue: 8 });
});

void test("parseCatalog rejects malformed and repeated uses items", () => {
    const cases: [string, RegExp][] = [
        ["wire.SetDraft", /uses must be a list/u],
        ["[wire.setDraft]", /uses item "wire\.setDraft"/u],
        ["[tool.ReadFile]", /uses item "tool\.ReadFile"/u],
        ["[model.SetDraft]", /uses item "model\.SetDraft"/u],
        ["[1]", /uses item 1 /u],
        ["[tool.shell, tool.shell]", /uses lists tool\.shell twice/u],
    ];
    for (const [uses, problem] of cases) {
        assert.throws(
            () =>
                parseCatalog(
                    `a.b: { title: T, uses: ${uses}, web: yes, android: yes }`,
                ),
            problem,
            uses,
        );
    }
});

void test("parseCatalog reports all problems at once", () => {
    assert.throws(
        () => parseCatalog("a.b: { web: yes }\nBad: { title: T, web: yes }"),
        (error: Error) => {
            assert.match(error.message, /a\.b: title/u);
            assert.match(error.message, /a\.b: android/u);
            assert.match(error.message, /Bad: id/u);
            assert.match(error.message, /Bad: android/u);
            return true;
        },
    );
});
