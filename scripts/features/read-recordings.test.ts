import assert from "node:assert/strict";
import test from "node:test";

import { isManifest, parseFrame } from "./read-recordings.ts";

const MANIFEST = {
    client: "android",
    file: "JourneysTest.kt",
    title: "aReplyStreams",
    featureIds: ["turn.send"],
    durationMs: 1200,
    steps: [
        {
            index: 1,
            key: "stream-at-gate",
            label: "Stream",
            screenshotFile: "a-reply-streams-step-01.png",
            viewport: { width: 411, height: 891 },
            requestsCaptured: [
                { model: "m", stream: true, lastUserText: "Hello" },
            ],
        },
    ],
};

void test("isManifest accepts the shared format and rejects a drifted writer", () => {
    assert.ok(isManifest(MANIFEST));
    const [step] = MANIFEST.steps;
    for (const changed of [
        { ...MANIFEST, client: "ios" },
        { ...MANIFEST, featureIds: "turn.send" },
        { ...MANIFEST, steps: [{ ...step, viewport: undefined }] },
        { ...MANIFEST, steps: [{ ...step, requestsCaptured: [{}] }] },
    ]) {
        assert.ok(!isManifest(changed), JSON.stringify(changed));
    }
});

void test("parseFrame reads the size of a PNG and rejects other content", () => {
    const onePixel =
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    assert.deepEqual(parseFrame(Buffer.from(onePixel, "base64")), {
        width: 1,
        height: 1,
        data: onePixel,
    });
    assert.throws(() => parseFrame(Buffer.from("<html>")), /not a PNG/u);
});
