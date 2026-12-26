import assert from "node:assert/strict";
import test from "node:test";

import type { Journey } from "./check-journeys.ts";
import { parseCatalog } from "./feature-catalog.ts";
import { renderReport } from "./render-report.ts";

function journey(client: Journey["client"], ...featureIds: string[]): Journey {
    return { client, file: "journeys", name: "a journey", featureIds };
}

void test("renderReport prints totals, open gaps, and the status and journeys of each feature", () => {
    const features = parseCatalog(`
turn.send: { title: Send | stream, web: yes, android: yes }
turn.params: { title: Set parameters, web: yes, android: { gap: 232 } }
app.engine-failure: { title: Explain a failure, web: { na: Served by the daemon }, desktop: yes, android: yes }
`);
    const report = renderReport(features, [
        journey("web", "turn.send"),
        journey("web", "turn.send", "turn.params"),
        journey("android", "turn.send"),
    ]);
    assert.equal(
        report,
        String.raw`# Feature report

3 features, 1 open gaps, 3 journeys

| Client | Yes | Gap | N/A | Features with a journey |
| --- | --- | --- | --- | --- |
| web | 2 | 0 | 1 | 2 |
| desktop | 3 | 0 | 0 | 0 |
| android | 2 | 1 | 0 | 1 |

## Open gaps

- ${"`turn.params`"} on android: #232 (Set parameters)

## Features

| Feature | Title | Web | Desktop | Android |
| --- | --- | --- | --- | --- |
| ${"`turn.send`"} | Send \| stream | yes, journeys: 2 | yes | yes, journeys: 1 |
| ${"`turn.params`"} | Set parameters | yes, journeys: 1 | yes | gap #232 |
| ${"`app.engine-failure`"} | Explain a failure | n/a: Served by the daemon | yes | yes |`,
    );
});

void test("renderReport states that no gap is open", () => {
    const report = renderReport(
        parseCatalog("turn.send: { title: Send, web: yes, android: yes }"),
        [],
    );
    assert.match(report, /## Open gaps\n\nNone\.\n/u);
});
