import assert from "node:assert/strict";
import test from "node:test";

import {
    CRATE_DAG,
    checkCrateArchitecture,
    checkCrateDag,
    checkNpmDependencyRanges,
} from "./architecture-rules.ts";

const LINTS = "[lints]\nworkspace = true\n";
const WORKSPACE_CARGO = '[workspace.dependencies]\nserde = "1.0"\n';

function manifest(name: string, body: string) {
    return {
        path: `crates/${name}/Cargo.toml`,
        text: `[package]\nname = "${name}"\n${body}${LINTS}`,
    };
}

function chronoWorkspace(options: string): string {
    return `[workspace.dependencies]\nchrono = { version = "0.4.45", ${options} }\n`;
}

function architectureProblems(
    workspaceCargoToml: string,
    ...manifests: { path: string; text: string }[]
): string[] {
    const problems: string[] = [];
    checkCrateArchitecture(workspaceCargoToml, manifests, problems);
    return problems;
}

void test("checkCrateArchitecture enforces flat layout, workspace lints, versions, and CRATE_DAG membership", () => {
    const problems = architectureProblems(
        '[workspace.dependencies]\ntokio = "^1.53"\n',
        {
            path: "crates/lemma-fs/Cargo.toml",
            text: '[package]\nname = "lemma-fs"\n',
        },
        {
            path: "crates/nested/lemma-unknown/Cargo.toml",
            text: `[package]\nname = "lemma-unknown"\n${LINTS}`,
        },
    );
    assert.deepEqual(problems, [
        'Cargo.toml: tokio version "^1.53" must write bare release components without range operators',
        "crates/lemma-fs/Cargo.toml: crate must opt into [lints] workspace = true",
        "crates/nested/lemma-unknown/Cargo.toml: crates must sit flat under crates/lemma-<name>/Cargo.toml",
        "crates/nested/lemma-unknown/Cargo.toml: crate lemma-unknown is missing from CRATE_DAG",
    ]);
});

void test("checkCrateArchitecture matches normal dependencies with CRATE_DAG exactly", () => {
    assert.deepEqual(
        architectureProblems(
            WORKSPACE_CARGO,
            manifest(
                "lemma-session",
                "[dependencies]\nlemma-core.workspace = true\n[dependencies.lemma-fs]\nworkspace = true\n",
            ),
        ),
        [],
        "inline keys and table headers both count",
    );
    assert.deepEqual(
        architectureProblems(
            WORKSPACE_CARGO,
            manifest(
                "lemma-session",
                "[dependencies]\nlemma-core.workspace = true\n[target.'cfg(windows)'.dependencies]\nlemma-workspace.workspace = true\n[dev-dependencies]\nlemma-fs.workspace = true\n",
            ),
        ),
        [
            "crates/lemma-session/Cargo.toml: lemma-session cannot have lemma-workspace as a normal dependency; CRATE_DAG allows lemma-core, lemma-fs",
            "crates/lemma-session/Cargo.toml: CRATE_DAG lists lemma-fs for lemma-session, which is no normal dependency of it",
        ],
    );
});

void test("checkCrateArchitecture keeps dev and build dependencies within CRATE_DAG", () => {
    const deps =
        "[dependencies]\nlemma-core.workspace = true\nlemma-http.workspace = true\n";
    assert.deepEqual(
        architectureProblems(
            WORKSPACE_CARGO,
            manifest(
                "lemma-ai",
                `${deps}[dev-dependencies]\nlemma-http = { workspace = true, features = ["test-util"] }\n[build-dependencies]\nlemma-core.workspace = true\n`,
            ),
        ),
        [],
    );
    assert.deepEqual(
        architectureProblems(
            WORKSPACE_CARGO,
            manifest(
                "lemma-ai",
                `${deps}[dev-dependencies]\nlemma-provider.workspace = true\n[build-dependencies.renamed]\npackage = "lemma-engine"\nworkspace = true\n`,
            ),
        ),
        [
            "crates/lemma-ai/Cargo.toml: lemma-ai cannot have lemma-provider as a dev dependency; CRATE_DAG allows lemma-core, lemma-http",
            "crates/lemma-ai/Cargo.toml: lemma-ai cannot have lemma-engine as a build dependency; CRATE_DAG allows lemma-core, lemma-http",
        ],
    );
});

void test("checkCrateArchitecture keeps external crates with their owners", () => {
    const problems = architectureProblems(
        WORKSPACE_CARGO,
        manifest(
            "lemma-fs",
            "[dependencies]\nreqwest.workspace = true\nrusqlite.workspace = true\n[dev-dependencies]\nscraper.workspace = true\n[target.'cfg(windows)'.dependencies]\nwindows-sys.workspace = true\n[target.'cfg(not(windows))'.dependencies.libc]\nworkspace = true\n",
        ),
    );
    assert.deepEqual(problems, [
        "crates/lemma-fs/Cargo.toml: lemma-fs cannot depend on reqwest, which belongs to lemma-http",
        "crates/lemma-fs/Cargo.toml: lemma-fs cannot depend on rusqlite, which belongs to lemma-provider",
        "crates/lemma-fs/Cargo.toml: lemma-fs cannot depend on scraper, which belongs to lemma-tool",
        "crates/lemma-fs/Cargo.toml: lemma-fs cannot depend on windows-sys, which belongs to lemma-workspace",
        "crates/lemma-fs/Cargo.toml: lemma-fs cannot depend on libc, which belongs to lemma-workspace",
    ]);
});

void test("checkCrateArchitecture keeps pure crates free of I/O, async runtimes, and the clock", () => {
    const pure = manifest(
        "lemma-core",
        "[dependencies]\nchrono.workspace = true\nserde.workspace = true\n[dev-dependencies]\nserde-saphyr.workspace = true\n",
    );
    assert.deepEqual(
        architectureProblems(
            chronoWorkspace('default-features = false, features = ["now"]'),
            pure,
        ),
        [],
    );
    for (const options of [
        'features = ["now"]',
        'default-features = false, features = ["clock"]',
    ]) {
        assert.deepEqual(architectureProblems(chronoWorkspace(options), pure), [
            "crates/lemma-core/Cargo.toml: pure crate lemma-core must use chrono without clock",
        ]);
    }
    assert.deepEqual(
        architectureProblems(
            WORKSPACE_CARGO,
            manifest(
                "lemma-core",
                '[dependencies]\nuuid.workspace = true\n[dependencies.chrono]\nworkspace = true\nfeatures = [\n    "clock",\n]\n[dev-dependencies]\ntokio.workspace = true\n',
            ),
        ),
        [
            "crates/lemma-core/Cargo.toml: pure crate lemma-core cannot have uuid as a normal dependency",
            "crates/lemma-core/Cargo.toml: pure crate lemma-core must use chrono without clock",
            "crates/lemma-core/Cargo.toml: pure crate lemma-core cannot have tokio as a dev dependency",
        ],
    );
});

void test("checkCrateArchitecture fails closed when [workspace.dependencies] is missing or empty", () => {
    for (const workspaceCargoToml of [
        "",
        "[workspace]\nmembers = []\n",
        "[workspace.dependencies]\n# empty\n[workspace.lints]\n",
    ]) {
        assert.deepEqual(
            architectureProblems(workspaceCargoToml, manifest("lemma-fs", "")),
            ["Cargo.toml: missing or empty [workspace.dependencies] section"],
        );
    }
});

void test("checkCrateDag accepts CRATE_DAG and rejects cycles, unknown crates, and missing manifests", () => {
    const manifests = Object.keys(CRATE_DAG).map((name) => manifest(name, ""));
    const accepted: string[] = [];
    checkCrateDag(CRATE_DAG, manifests, accepted);
    assert.deepEqual(accepted, []);

    const rejected: string[] = [];
    checkCrateDag(
        {
            "lemma-core": [],
            "lemma-fs": ["lemma-session"],
            "lemma-session": ["lemma-core", "lemma-fs", "lemma-gone"],
        },
        [manifest("lemma-core", ""), manifest("lemma-fs", "")],
        rejected,
    );
    assert.deepEqual(rejected, [
        "CRATE_DAG: lemma-session has no manifest under crates/",
        "CRATE_DAG: lemma-session lists unknown crate lemma-gone",
        "CRATE_DAG: dependency cycle among or below lemma-fs, lemma-session",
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
