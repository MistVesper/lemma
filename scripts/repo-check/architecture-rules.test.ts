import assert from "node:assert/strict";
import test from "node:test";

import {
    checkCrateArchitecture,
    checkMobileBoundaries,
    checkNpmDependencyRanges,
    checkProtoBuildList,
    checkSqlOwnership,
} from "./architecture-rules.ts";

void test("checkCrateArchitecture enforces layer ordering, sqlx isolation, and workspace lints", () => {
    const problems: string[] = [];
    checkCrateArchitecture(
        '[workspace.dependencies]\ntokio = "^1.53"\n',
        [
            {
                path: "crates/shared/lemma-agent/Cargo.toml",
                text: '[package]\nname = "lemma-agent"\n[dependencies]\nlemma-rpc.workspace = true\nsqlx.workspace = true\n',
            },
            {
                path: "crates/shared/lemma-unknown/Cargo.toml",
                text: '[package]\nname = "lemma-unknown"\n[lints]\nworkspace = true\n',
            },
        ],
        problems,
    );
    assert.equal(problems.length, 5);
});

void test("checkSqlOwnership restricts SQL table access and cross-file duplicate queries", () => {
    const problems: string[] = [];
    const dupQuery =
        "SELECT id, title, leaf_id, directory, created_at, updated_at FROM session_index WHERE id = ?";
    checkSqlOwnership(
        [
            {
                path: "crates/shared/lemma-rpc/src/session_rpc.rs",
                text: 'const Q: &str = "SELECT id FROM session_index";',
            },
            {
                path: "crates/shared/lemma-session/src/session_service/sessions.rs",
                text: `const A: &str = "${dupQuery}";`,
            },
            {
                path: "crates/shared/lemma-session/src/session_service/rebuild.rs",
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
        "crates/shared/lemma-proto/build.rs",
        '".files(&["../../../proto/lemma/v1/errors.proto"])"',
        problems,
    );
    assert.equal(problems.length, 1);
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

void test("checkMobileBoundaries enforces cross-feature and commonMain JVM boundaries", () => {
    const problems: string[] = [];
    checkMobileBoundaries(
        [
            {
                path: "mobile/shared/src/commonMain/kotlin/io/github/mistvesper/lemma/ui/provider/ProviderScreen.kt",
                text: "import java.io.File\nimport io.github.mistvesper.lemma.ui.session.SessionViewModel\n",
            },
        ],
        problems,
    );
    assert.equal(problems.length, 2);
});
