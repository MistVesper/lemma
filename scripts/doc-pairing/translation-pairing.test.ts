import assert from "node:assert/strict";
import test from "node:test";

import { isExcluded, isGeneratedPair } from "./translation-pairing.ts";

void test("generated pairs are excluded from recording", () => {
    for (const file of ["docs/glossary/README.md", "docs/features/matrix.md"]) {
        assert.ok(isGeneratedPair(file), file);
        assert.ok(isExcluded(file), file);
    }
});

void test("handwritten documents beside generated pairs are recorded", () => {
    for (const file of ["docs/features/README.md", "docs/pairing/README.md"]) {
        assert.ok(!isGeneratedPair(file), file);
        assert.ok(!isExcluded(file), file);
    }
});
