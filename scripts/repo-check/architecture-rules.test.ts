import assert from "node:assert/strict";
import test from "node:test";

import {
    checkCrateArchitecture,
    checkMobileBoundaries,
    checkNpmDependencyRanges,
    checkPathRuleCoverage,
    checkProtoBuildList,
    checkSqlOwnership,
} from "./architecture-rules.ts";

void test("checkCrateArchitecture enforces flat layout, layer ordering, sqlx/proto isolation, and workspace lints", () => {
    const problems: string[] = [];
    checkCrateArchitecture(
        '[workspace.dependencies]\ntokio = "^1.53"\n',
        [
            {
                path: "crates/lemma-exec/Cargo.toml",
                text: '[package]\nname = "lemma-exec"\n[dependencies]\nlemma-engine.workspace = true\nsqlx.workspace = true\n',
            },
            {
                path: "crates/lemma-core/Cargo.toml",
                text: '[package]\nname = "lemma-core"\n[dependencies]\nlemma-proto.workspace = true\n[lints]\nworkspace = true\n',
            },
            {
                path: "crates/nested/lemma-unknown/Cargo.toml",
                text: '[package]\nname = "lemma-unknown"\n[lints]\nworkspace = true\n',
            },
        ],
        problems,
    );
    assert.equal(problems.length, 7);
});

void test("checkCrateArchitecture applies dependency rules to dev, build, and target sections", () => {
    const problems: string[] = [];
    checkCrateArchitecture(
        "",
        [
            {
                path: "crates/lemma-engine/Cargo.toml",
                text: '[package]\nname = "lemma-engine"\n[dependencies]\nlemma-store.workspace = true\n[dev-dependencies]\nlemma-store = { workspace = true, features = ["test-util"] }\nsqlx.workspace = true\n[lints]\nworkspace = true\n',
            },
            {
                path: "crates/lemma-store/Cargo.toml",
                text: "[package]\nname = \"lemma-store\"\n[build-dependencies]\nlemma-exec.workspace = true\n[target.'cfg(windows)'.dependencies]\nlemma-daemon.workspace = true\n[lints]\nworkspace = true\n",
            },
        ],
        problems,
    );
    assert.deepEqual(problems, [
        "crates/lemma-engine/Cargo.toml: only lemma-store may depend on sqlx",
        "crates/lemma-store/Cargo.toml: lemma-store (layer 1) cannot depend on higher-layer lemma-exec (layer 2)",
        "crates/lemma-store/Cargo.toml: lemma-store (layer 1) cannot depend on higher-layer lemma-daemon (layer 4)",
        "crates/lemma-store/Cargo.toml: shared crate lemma-store cannot depend on host crate lemma-daemon",
    ]);
});

void test("checkSqlOwnership restricts SQL table access and cross-file duplicate queries", () => {
    const problems: string[] = [];
    const dupQuery =
        "SELECT id, title, leaf_id, directory, created_at, updated_at FROM session_index WHERE id = ?";
    checkSqlOwnership(
        [
            {
                path: "crates/lemma-engine/src/rpc/session_rpc.rs",
                text: 'const Q: &str = "SELECT id FROM session_index";',
            },
            {
                path: "crates/lemma-store/src/session/session_service/sessions.rs",
                text: `const A: &str = "${dupQuery}";`,
            },
            {
                path: "crates/lemma-store/src/session/session_service/rebuild.rs",
                text: `const B: &str = "${dupQuery}";`,
            },
        ],
        problems,
    );
    assert.equal(problems.length, 2);
});

void test("checkProtoBuildList detects missing proto files in lemma-proto build.rs", () => {
    const problems: string[] = [];
    checkProtoBuildList(
        ["proto/lemma/v1/errors.proto", "proto/lemma/v1/new.proto"],
        "crates/lemma-proto/build.rs",
        '".files(&["../../proto/lemma/v1/errors.proto"])"',
        problems,
    );
    assert.equal(problems.length, 1);
});

void test("checkProtoBuildList fails when build.rs lists no proto files", () => {
    const problems: string[] = [];
    checkProtoBuildList([], "crates/lemma-proto/build.rs", "", problems);
    assert.deepEqual(problems, [
        "crates/lemma-proto/build.rs: connectrpc_build lists no proto files",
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
