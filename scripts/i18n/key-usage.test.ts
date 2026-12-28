import assert from "node:assert/strict";
import path from "node:path";
import test from "node:test";

import { ROOT_DIR } from "../shared/repository.ts";
import { unusedKeys } from "./key-usage.ts";
import { MESSAGE_DIR, readI18nSource, readI18nSources } from "./read-i18n.ts";

for (const platform of ["web", "android"] as const) {
    void test(`every message declared for ${platform} is used there`, () => {
        const entries = readI18nSources(path.join(ROOT_DIR, MESSAGE_DIR));
        assert.deepEqual(unusedKeys(entries, platform), []);
    });

    void test(`reports a message declared for ${platform} that nothing uses`, () => {
        const text = { en: "Text", zh: "文案" };
        const entries = readI18nSource(
            {
                common: { save: text, neverUsed: text },
                failure: { neverUsed: text },
            },
            "fixture.yaml",
        );
        assert.deepEqual(unusedKeys(entries, platform), ["common.neverUsed"]);
    });
}
