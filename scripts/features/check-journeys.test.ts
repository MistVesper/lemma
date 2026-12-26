import assert from "node:assert/strict";
import test from "node:test";

import { checkJourneys, parseJourneys } from "./check-journeys.ts";
import type { Journey } from "./check-journeys.ts";
import { parseCatalog } from "./feature-catalog.ts";

const FEATURES = parseCatalog(`
turn.send: { title: Send, web: yes, android: yes }
turn.params: { title: Params, web: yes, android: { gap: 232 } }
app.engine-failure: { title: Explain, web: { na: Reason }, desktop: yes, android: yes }
`);

function journey(client: Journey["client"], ...featureIds: string[]): Journey {
    return { client, file: "journeys", name: "a journey", featureIds };
}

void test("parseJourneys reads the tags of Playwright titles", () => {
    const journeys = parseJourneys({
        client: "web",
        file: "web-journeys.spec.ts",
        text: `test.beforeEach(async ({ page }) => {});
test("@feature:turn.send streams a reply", async ({ page }) => {
    test.skip(process.platform === "linux", "No display");
    expect(/reply/u.test(text)).toBe(true);
});
test.only(
    "@feature:turn.stop @feature:session.list stops a reply",
    async () => {},
);
// test("@feature:turn.steer steers", async () => {});
test("streams without a tag", async () => {});
test(title, async () => {});
`,
    });
    assert.deepEqual(
        journeys.map(({ name, featureIds }) => [name, featureIds]),
        [
            ["@feature:turn.send streams a reply", ["turn.send"]],
            [
                "@feature:turn.stop @feature:session.list stops a reply",
                ["turn.stop", "session.list"],
            ],
            ["streams without a tag", []],
            ["a test without a literal title", []],
        ],
    );
});

void test("parseJourneys reads the tags of the KDoc on each Kotlin test", () => {
    const journeys = parseJourneys({
        client: "android",
        file: "AndroidJourneysTest.kt",
        text: `/** Journeys of @feature:turn.steer. */
@RunWith(RobolectricTestRunner::class)
class AndroidJourneysTest {
    /** @feature:turn.send */
    @Test
    fun aReplyStreams() {}

    /**
     * Stops a reply.
     *
     * @feature:turn.stop
     */
    @Config(sdk = [35])
    @Test
    fun aReplyStops() {}

    /** @feature:session.list */
    private fun open() {}

    @Test
    fun untagged() {}
}
`,
    });
    assert.deepEqual(
        journeys.map(({ name, featureIds }) => [name, featureIds]),
        [
            ["aReplyStreams", ["turn.send"]],
            ["aReplyStops", ["turn.stop"]],
            ["untagged", []],
        ],
    );
});

void test("checkJourneys accepts tags of features the client has", () => {
    assert.deepEqual(
        checkJourneys(FEATURES, [
            journey("web", "turn.send", "turn.params"),
            journey("desktop", "app.engine-failure"),
            journey("android", "turn.send"),
        ]),
        [],
    );
});

void test("checkJourneys reports untagged journeys, unknown ids, and features the client lacks", () => {
    assert.deepEqual(
        checkJourneys(FEATURES, [
            journey("web"),
            journey("web", "turn.sent"),
            journey("android", "turn.send", "turn.params"),
            journey("web", "app.engine-failure"),
        ]),
        [
            'journeys: "a journey" has no @feature:<id> tag',
            "journeys: @feature:turn.sent is not in the catalog",
            "journeys: @feature:turn.params is gap for android",
            "journeys: @feature:app.engine-failure is na for web",
        ],
    );
});
