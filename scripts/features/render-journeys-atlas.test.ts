import assert from "node:assert/strict";
import test from "node:test";

import type { Journey } from "./check-journeys.ts";
import { parseCatalog } from "./feature-catalog.ts";
import type { Client } from "./feature-catalog.ts";
import type { Recording } from "./read-recordings.ts";
import { alignStepKeys, renderJourneysAtlas } from "./render-journeys-atlas.ts";
import type { AtlasSources } from "./render-journeys-atlas.ts";

const ROLES =
    "canvas surface-low surface fill hover text text-secondary text-tertiary border outline scrim";
const theme = (color: string) =>
    new Map(ROLES.split(" ").map((role) => [role, color]));

const FEATURES = parseCatalog(`
turn.send: { title: Send <now>, zh: 发送, uses: [surface.Submit], web: yes, android: yes }
turn.params: { title: Set parameters, zh: 设置参数, web: yes, android: { gap: 232 } }
tool.shell: { title: Run a command, zh: 运行命令, web: yes, android: yes }
`);

function journey(client: Client, ...featureIds: string[]): Journey {
    return { client, file: `${client}.ts`, name: "sends", featureIds };
}

function recording(client: Client, ...keys: string[]): Recording {
    return {
        client,
        file: `${client}.ts`,
        title: "sends",
        featureIds: ["turn.send"],
        durationMs: 1500,
        recordedAt: new Date("2026-01-02T03:04:05Z"),
        steps: keys.map((key, index) => ({
            index: index + 1,
            key,
            label: `${client} ${key}`,
            screenshotFile: `${key}.png`,
            viewport: { width: 411, height: 891 },
            requestsCaptured:
                index === 0
                    ? [{ model: "m", stream: true, lastUserText: "<b>&" }]
                    : [],
            frame: { width: 822, height: 1782, data: `${client}${index}` },
        })),
    };
}

function render(changes: Partial<AtlasSources> = {}): string {
    return renderJourneysAtlas({
        features: FEATURES,
        journeys: [
            journey("web", "turn.send"),
            journey("desktop", "turn.send"),
            journey("android", "turn.send"),
        ],
        recordings: [
            recording("web", "stream", "complete", "reopen"),
            recording("desktop", "stream", "complete"),
            recording("android", "stream", "complete", "reopen"),
        ],
        themes: { light: theme("#ffffff"), dark: theme("#121212") },
        generatedAt: new Date("2026-01-02T03:05:00Z"),
        ...changes,
    });
}

/** The cells of the row of step `key`: the label or the empty reason. */
function rowOf(page: string, key: string): string[] {
    const row = page
        .split(`<div class="key"><code>${key}</code></div>`)[1]!
        .split('<div class="key">')[0]!
        .split("</section>")[0]!;
    return [...row.matchAll(/alt="([^"]*)"|class="empty">([^<]*)</gu)].map(
        ([, label, reason]) => label ?? reason ?? "",
    );
}

function order(...journeys: string[][]): string[] {
    return alignStepKeys(journeys.map((keys) => recording("web", ...keys)));
}

void test("alignStepKeys keeps journey order and places keys only one client has", () => {
    assert.deepEqual(order(["a", "b", "c"], ["a", "b"]), ["a", "b", "c"]);
    assert.deepEqual(order(["a", "c"], ["a", "b", "c"]), ["a", "b", "c"]);
    assert.deepEqual(order(["b"], ["a", "b", "c"]), ["a", "b", "c"]);
    assert.deepEqual(order(), []);
});

void test("renderJourneysAtlas aligns the frames of the clients by step key", () => {
    const page = render();
    assert.deepEqual(rowOf(page, "complete"), [
        "Web: web complete",
        "Desktop: desktop complete",
        "Android: android complete",
    ]);
    assert.deepEqual(rowOf(page, "reopen"), [
        "Web: web reopen",
        "The journey has no such step",
        "Android: android reopen",
    ]);
});

void test("renderJourneysAtlas states why a client has no frames", () => {
    const web = recording("web", "stream");
    assert.deepEqual(rowOf(render({ recordings: [web] }), "stream"), [
        "Web: web stream",
        "Not run in this local pass",
        "Not run in this local pass",
    ]);
    const failed = render({
        journeys: [
            journey("web", "turn.send"),
            journey("android", "turn.send"),
            journey("android", "tool.shell"),
        ],
        recordings: [
            web,
            { ...recording("android", "run"), featureIds: ["tool.shell"] },
        ],
    });
    assert.deepEqual(rowOf(failed, "stream"), [
        "Web: web stream",
        "No journey for this feature",
        "The journey is not recorded: it failed or did not run",
    ]);
});

void test("renderJourneysAtlas renders a page before any journey has run", () => {
    const page = render({ recordings: [] });
    assert.equal(page.match(/Not run in this local pass/gu)?.length, 3);
    assert.match(page, /No journey of this feature is recorded/u);
});

void test("renderJourneysAtlas lists features without a journey or with a gap", () => {
    const backlog = render().split("Coverage backlog and open gaps")[1]!;
    assert.match(backlog, /2 of 3 features/u);
    assert.match(backlog, /turn\.params[\s\S]*Gap #232[\s\S]*tool\.shell/u);
    assert.doesNotMatch(backlog, /turn\.send/u);
});

void test("renderJourneysAtlas escapes text and loads nothing from the network", () => {
    const page = render();
    assert.ok(page.includes("Send &lt;now&gt;"));
    assert.ok(page.includes("<dd>&lt;b&gt;&amp;</dd>"));
    assert.equal(page.match(/src="data:image\/png;base64,/gu)?.length, 8);
    assert.doesNotMatch(page, /https?:|src="(?!data:)|url\(|@import/u);
});
