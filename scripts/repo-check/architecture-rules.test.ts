import assert from "node:assert/strict";
import test from "node:test";

import {
    checkCrateArchitecture,
    checkMobileBoundaries,
    checkNpmDependencyRanges,
    checkPathRuleCoverage,
    crateDependents,
} from "./architecture-rules.ts";

void test("checkCrateArchitecture enforces flat layout, layer ordering, and workspace lints", () => {
    const problems: string[] = [];
    checkCrateArchitecture(
        '[workspace.dependencies]\ntokio = "^1.53"\n',
        [
            {
                path: "crates/lemma-exec/Cargo.toml",
                text: '[package]\nname = "lemma-exec"\n[dependencies]\nlemma-engine.workspace = true\n',
            },
            {
                path: "crates/nested/lemma-unknown/Cargo.toml",
                text: '[package]\nname = "lemma-unknown"\n[lints]\nworkspace = true\n',
            },
        ],
        problems,
    );
    assert.equal(problems.length, 5);
});

void test("checkCrateArchitecture applies dependency rules to dev, build, and target sections", () => {
    const problems: string[] = [];
    checkCrateArchitecture(
        "",
        [
            {
                path: "crates/lemma-engine/Cargo.toml",
                text: '[package]\nname = "lemma-engine"\n[dependencies]\nlemma-store.workspace = true\n[dev-dependencies]\nlemma-daemon.workspace = true\n[lints]\nworkspace = true\n',
            },
            {
                path: "crates/lemma-store/Cargo.toml",
                text: "[package]\nname = \"lemma-store\"\n[build-dependencies]\nlemma-exec.workspace = true\n[target.'cfg(windows)'.dependencies]\nlemma-daemon.workspace = true\n[lints]\nworkspace = true\n",
            },
        ],
        problems,
    );
    assert.deepEqual(problems, [
        "crates/lemma-engine/Cargo.toml: lemma-engine (layer 3) cannot depend on higher-layer lemma-daemon (layer 4)",
        "crates/lemma-engine/Cargo.toml: shared crate lemma-engine cannot depend on host crate lemma-daemon",
        "crates/lemma-store/Cargo.toml: lemma-store (layer 1) cannot depend on higher-layer lemma-exec (layer 2)",
        "crates/lemma-store/Cargo.toml: lemma-store (layer 1) cannot depend on higher-layer lemma-daemon (layer 4)",
        "crates/lemma-store/Cargo.toml: shared crate lemma-store cannot depend on host crate lemma-daemon",
    ]);
});

void test("checkCrateArchitecture rejects dependencies between crates of one shared layer", () => {
    const problems: string[] = [];
    checkCrateArchitecture(
        "",
        [
            {
                path: "crates/lemma-surface/Cargo.toml",
                text: '[package]\nname = "lemma-surface"\n[dependencies]\nlemma-core.workspace = true\nlemma-store.workspace = true\n[lints]\nworkspace = true\n',
            },
            {
                path: "crates/lemma-store/Cargo.toml",
                text: '[package]\nname = "lemma-store"\n[dev-dependencies]\nlemma-surface.workspace = true\n[lints]\nworkspace = true\n',
            },
        ],
        problems,
    );
    assert.deepEqual(problems, [
        "crates/lemma-surface/Cargo.toml: lemma-surface (layer 1) cannot depend on sibling crate lemma-store (layer 1)",
        "crates/lemma-store/Cargo.toml: lemma-store (layer 1) cannot depend on sibling crate lemma-surface (layer 1)",
    ]);
});

void test("checkNpmDependencyRanges enforces full ^x.y.z npm ranges", () => {
    const problems: string[] = [];
    checkNpmDependencyRanges(
        [
            {
                path: "web/package.json",
                text: '{"dependencies":{"react":"^19"}}',
            },
        ],
        problems,
    );
    assert.equal(problems.length, 1);
});

void test("checkMobileBoundaries enforces cross-feature boundaries and rejects commonMain/commonTest Kotlin files", () => {
    const problems: string[] = [];
    checkMobileBoundaries(
        [
            {
                path: "mobile/shared/src/androidMain/kotlin/io/github/mistvesper/lemma/ui/provider/ProviderScreen.kt",
                text: "import io.github.mistvesper.lemma.ui.session.SessionViewModel\n",
            },
            {
                path: "mobile/shared/src/commonMain/kotlin/io/github/mistvesper/lemma/Sample.kt",
                text: "package io.github.mistvesper.lemma\n",
            },
        ],
        problems,
    );
    assert.equal(problems.length, 2);
});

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

void test("crateDependents maps each workspace crate to its sorted direct dependents", () => {
    const dependents = crateDependents([
        {
            path: "crates/lemma-core/Cargo.toml",
            text: '[package]\nname = "lemma-core"\n[dependencies]\nserde = "1"\n',
        },
        {
            path: "crates/lemma-store/Cargo.toml",
            text: '[package]\nname = "lemma-store"\n[dependencies]\nlemma-core.workspace = true\n[dev-dependencies]\nlemma-core.workspace = true\n',
        },
        {
            path: "crates/lemma-engine/Cargo.toml",
            text: '[package]\nname = "lemma-engine"\n[dependencies]\nlemma-store.workspace = true\nlemma-core.workspace = true\n',
        },
        {
            path: "crates/lemma-daemon/Cargo.toml",
            text: '[package]\nname = "lemma-daemon"\n[dependencies]\nlemma-engine.workspace = true\n',
        },
    ]);
    assert.deepEqual(dependents, {
        "lemma-core": ["lemma-engine", "lemma-store"],
        "lemma-engine": ["lemma-daemon"],
        "lemma-store": ["lemma-engine"],
    });
});
