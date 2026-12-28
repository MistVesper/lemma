import assert from "node:assert/strict";
import path from "node:path";
import test from "node:test";

import { parseCatalog, readCatalog } from "../features/feature-catalog.ts";
import { ROOT_DIR } from "../shared/repository.ts";
import { checkGaps } from "./check-gaps.ts";
import { MESSAGE_DIR, readI18nSource, readI18nSources } from "./read-i18n.ts";

const FEATURES = parseCatalog(
    "turn.params: { title: Params, zh: 参数, web: yes, android: { gap: 232 } }",
);

function entriesWithGap(gap: number) {
    return readI18nSource(
        {
            session: {
                params: { en: "Text", zh: "文案", platforms: ["web"], gap },
            },
        },
        "fixture.yaml",
    );
}

void test("every gap in the message sources has a known parity issue", () => {
    const entries = readI18nSources(path.join(ROOT_DIR, MESSAGE_DIR));
    assert.deepEqual(checkGaps(entries, readCatalog()), []);
});

void test("checkGaps accepts gaps of the catalog", () => {
    assert.deepEqual(checkGaps(entriesWithGap(232), FEATURES), []);
});

void test("checkGaps reports an issue that tracks no gap", () => {
    assert.deepEqual(checkGaps(entriesWithGap(305), FEATURES), [
        "session.params: gap 305 is neither a gap in docs/features/features.yaml nor a copy-only parity issue",
    ]);
    assert.deepEqual(checkGaps(entriesWithGap(308), FEATURES), [
        "session.params: gap 308 is neither a gap in docs/features/features.yaml nor a copy-only parity issue",
    ]);
    assert.deepEqual(checkGaps(entriesWithGap(999), FEATURES), [
        "session.params: gap 999 is neither a gap in docs/features/features.yaml nor a copy-only parity issue",
    ]);
});
