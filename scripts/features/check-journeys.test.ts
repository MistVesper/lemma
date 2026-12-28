import assert from "node:assert/strict";
import test from "node:test";

import { checkJourneys, parseJourneys } from "./check-journeys.ts";
import type { Journey } from "./check-journeys.ts";
import { CLIENTS, parseCatalog } from "./feature-catalog.ts";

const FEATURES = parseCatalog(`
turn.send: { title: Send, zh: 标题, web: yes, android: yes }
turn.stop: { title: Stop, zh: 标题, web: yes, android: yes }
turn.params: { title: Params, zh: 标题, web: yes, android: { gap: 232 } }
app.engine-failure: { title: Explain, zh: 标题, web: { na: Reason }, desktop: yes, android: yes }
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

/** One journey per client, all covering `turn.send`. */
const SENDING = [
    journey("web", "turn.send"),
    journey("desktop", "turn.send"),
    journey("android", "turn.send"),
];

void test("checkJourneys accepts a feature with web and android journeys", () => {
    assert.deepEqual(
        checkJourneys(FEATURES, [
            ...SENDING,
            journey("web", "turn.stop"),
            journey("android", "turn.stop"),
        ]),
        [],
    );
});

void test("checkJourneys accepts desktop and android journeys of a feature web lacks", () => {
    assert.deepEqual(
        checkJourneys(FEATURES, [
            ...SENDING,
            journey("desktop", "app.engine-failure"),
            journey("android", "app.engine-failure"),
        ]),
        [],
    );
});

void test("checkJourneys requires an android journey once android has the feature", () => {
    const journeys = [...SENDING, journey("web", "turn.params")];
    assert.deepEqual(checkJourneys(FEATURES, journeys), []);
    assert.deepEqual(
        checkJourneys(
            parseCatalog(`
turn.send: { title: Send, zh: 标题, web: yes, android: yes }
turn.params: { title: Params, zh: 标题, web: yes, android: yes }
`),
            journeys,
        ),
        [
            "turn.params: android is yes and lacks an @feature:turn.params journey",
        ],
    );
});

for (const client of ["web", "desktop"] as const) {
    void test(`checkJourneys reports a ${client} journey without an android one`, () => {
        assert.deepEqual(
            checkJourneys(FEATURES, [...SENDING, journey(client, "turn.stop")]),
            [
                "turn.stop: android is yes and lacks an @feature:turn.stop journey",
            ],
        );
    });
}

void test("checkJourneys reports an android journey without a web or desktop one", () => {
    assert.deepEqual(
        checkJourneys(FEATURES, [
            ...SENDING,
            journey("android", "turn.stop", "app.engine-failure"),
        ]),
        [
            "turn.stop: web or desktop is yes and lacks an @feature:turn.stop journey",
            "app.engine-failure: web or desktop is yes and lacks an @feature:app.engine-failure journey",
        ],
    );
});

for (const client of CLIENTS) {
    void test(`checkJourneys reports ${client} without journeys`, () => {
        const problems = checkJourneys(
            FEATURES,
            SENDING.filter((each) => each.client !== client),
        );
        assert.ok(problems.includes(`${client} has no journeys`));
    });
}

void test("checkJourneys reports untagged journeys, unknown ids, and features the client lacks", () => {
    assert.deepEqual(
        checkJourneys(FEATURES, [
            ...SENDING,
            journey("web"),
            journey("web", "turn.sent"),
            journey("android", "turn.params"),
            journey("web", "turn.params", "app.engine-failure"),
            journey("android", "app.engine-failure"),
        ]),
        [
            'journeys: "a journey" has no @feature:<id> tag',
            "journeys: @feature:turn.sent is not in the catalog",
            "journeys: @feature:turn.params is gap for android",
            "journeys: @feature:app.engine-failure is na for web",
        ],
    );
});
