import assert from "node:assert/strict";
import test from "node:test";

import { checkPathRuleCoverage } from "./path-rules.ts";

void test("checkPathRuleCoverage fails when a path-based rule matches zero files", () => {
    const problems: string[] = [];
    checkPathRuleCoverage(
        ["crates/lemma-core/Cargo.toml"],
        [
            { name: "MATCHED", pattern: /^crates\/lemma-/u },
            { name: "STALE", pattern: /^legacy\/dir\//u },
        ],
        problems,
    );
    assert.equal(problems.length, 1);
    assert.equal(problems[0]?.includes("STALE"), true);
});
