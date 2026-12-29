import assert from "node:assert/strict";
import test from "node:test";

import { crateDependents } from "./crate-manifest.ts";

function manifest(name: string, body: string) {
    return {
        path: `crates/${name}/Cargo.toml`,
        text: `[package]\nname = "${name}"\n${body}[lints]\nworkspace = true\n`,
    };
}

void test("crateDependents maps each workspace crate to its sorted transitive dependents", () => {
    const dependents = crateDependents([
        manifest("lemma-core", '[dependencies]\nserde = "1"\n'),
        manifest(
            "lemma-session",
            "[dependencies]\nlemma-core.workspace = true\n[dev-dependencies]\nlemma-core.workspace = true\n",
        ),
        manifest(
            "lemma-engine",
            "[dependencies.lemma-session]\nworkspace = true\n",
        ),
        manifest(
            "lemma-daemon",
            "[dependencies]\nlemma-engine.workspace = true\n",
        ),
    ]);
    assert.deepEqual(dependents, {
        "lemma-core": ["lemma-daemon", "lemma-engine", "lemma-session"],
        "lemma-session": ["lemma-daemon", "lemma-engine"],
        "lemma-engine": ["lemma-daemon"],
    });
});
