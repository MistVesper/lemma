import assert from "node:assert/strict";
import test from "node:test";

import { CRATE_DAG } from "./architecture-rules.ts";
import { selectChecks } from "./check-plan.ts";
import { crateDependents } from "./crate-manifest.ts";

const HOSTS = ["lemma-daemon", "lemma-napi", "lemma-uniffi"];
const DEPENDENTS: Readonly<Record<string, readonly string[]>> = crateDependents(
    Object.entries(CRATE_DAG).map(([name, deps]) => ({
        path: `crates/${name}/Cargo.toml`,
        text: `[package]\nname = "${name}"\n[dependencies]\n${deps.map((dep) => `${dep}.workspace = true\n`).join("")}`,
    })),
);

function packages(...names: string[]): string {
    return names.map((name) => `-p ${name}`).join(" ");
}

void test("selectChecks cascades web/src/ui changes into web, desktop, source, and deadcode checks", () => {
    const plan = selectChecks(
        ["web/src/ui/composites/Wordmark.tsx"],
        DEPENDENTS,
    );
    assert.ok(plan.commands.includes("just web-test"));
    assert.ok(plan.commands.includes("just desktop-build"));
    assert.ok(plan.commands.includes("just source-check"));
    assert.ok(!plan.commands.includes("just dup-check"));
    assert.ok(plan.commands.includes("just deadcode-check"));
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks includes transitive crate dependents in combined cargo commands", () => {
    const sessionPlan = selectChecks(
        ["crates/lemma-session/src/session.rs"],
        DEPENDENTS,
    );
    const selected = packages(
        "lemma-daemon",
        "lemma-engine",
        "lemma-napi",
        "lemma-session",
        "lemma-uniffi",
    );
    assert.deepEqual(sessionPlan.commands, [
        "just rust-fmt-check",
        `cargo clippy ${selected} --all-targets -- -D warnings`,
        `cargo nextest run ${selected}`,
        "just glossary-check",
        "just source-check",
    ]);
    assert.deepEqual(sessionPlan.consentRequired, []);

    const hostPlan = selectChecks(
        ["crates/lemma-daemon/src/main.rs"],
        DEPENDENTS,
    );
    assert.ok(
        hostPlan.commands.includes(
            "cargo clippy -p lemma-daemon --all-targets -- -D warnings",
        ),
    );
    assert.ok(hostPlan.commands.includes("cargo nextest run -p lemma-daemon"));
    assert.deepEqual(hostPlan.consentRequired, []);
});

void test("selectChecks expands lemma-engine edits to direct host dependents", () => {
    const plan = selectChecks(["crates/lemma-engine/src/agent.rs"], DEPENDENTS);
    assert.ok(
        plan.commands.includes(
            "cargo clippy -p lemma-daemon -p lemma-engine -p lemma-napi -p lemma-uniffi --all-targets -- -D warnings",
        ),
    );
    assert.ok(
        plan.commands.includes(
            "cargo nextest run -p lemma-daemon -p lemma-engine -p lemma-napi -p lemma-uniffi",
        ),
    );
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks tests the engine and hosts but no client when a backend crate changes", () => {
    for (const crate of [
        "lemma-fs",
        "lemma-http",
        "lemma-ai",
        "lemma-provider",
        "lemma-session",
        "lemma-workspace",
        "lemma-tool",
        "lemma-engine",
    ]) {
        const plan = selectChecks([`crates/${crate}/src/lib.rs`], DEPENDENTS);
        const tests = `${plan.commands.find((command) => command.startsWith("cargo nextest run ")) ?? ""} `;
        for (const tested of [crate, "lemma-engine", ...HOSTS]) {
            assert.ok(tests.includes(`-p ${tested} `), `${crate}: ${tested}`);
        }
        const clients = plan.commands.filter((command) =>
            /^just (?:web|desktop|android)-/u.test(command),
        );
        assert.deepEqual(clients, [], crate);
        assert.deepEqual(plan.consentRequired, [], crate);
    }
});

void test("selectChecks runs every client's checks when lemma-core sources change", () => {
    const plan = selectChecks(
        ["crates/lemma-core/src/wire/session.rs"],
        DEPENDENTS,
    );
    assert.ok(plan.commands.includes("just web-build"));
    assert.ok(plan.commands.includes("just web-test"));
    assert.ok(plan.commands.includes("just desktop-build"));
    assert.deepEqual(plan.consentRequired, [
        "just android-lint-check",
        "just android-build",
        "just android-test",
    ]);

    const testPlan = selectChecks(
        ["crates/lemma-core/tests/wire.rs"],
        DEPENDENTS,
    );
    assert.ok(!testPlan.commands.includes("just web-build"));
    assert.deepEqual(testPlan.consentRequired, []);
});

void test("selectChecks runs every client's checks and the wasm lint when lemma-surface sources change", () => {
    const wasmLint =
        "cargo clippy -p lemma-surface --target wasm32-unknown-unknown -- -D warnings";
    const plan = selectChecks(
        ["crates/lemma-surface/src/session_surface.rs"],
        DEPENDENTS,
    );
    assert.ok(plan.commands.includes("just web-build"));
    assert.ok(plan.commands.includes("just web-test"));
    assert.ok(plan.commands.includes("just desktop-build"));
    assert.ok(
        plan.commands.includes(
            "cargo clippy -p lemma-surface -p lemma-uniffi --all-targets -- -D warnings",
        ),
    );
    assert.ok(plan.commands.includes(wasmLint));
    assert.deepEqual(plan.consentRequired, [
        "just android-lint-check",
        "just android-build",
        "just android-test",
    ]);

    const corePlan = selectChecks(
        ["crates/lemma-core/src/param_controls.rs"],
        DEPENDENTS,
    );
    assert.ok(corePlan.commands.includes(wasmLint));

    const workspacePlan = selectChecks(
        ["Cargo.lock", "crates/lemma-surface/src/session_surface.rs"],
        DEPENDENTS,
    );
    assert.ok(workspacePlan.commands.includes("just rust-lint-check"));
    assert.ok(!workspacePlan.commands.includes(wasmLint));
});

void test("selectChecks maps each client's host crate to that client's checks", () => {
    const napiPlan = selectChecks(["crates/lemma-napi/src/lib.rs"], DEPENDENTS);
    assert.ok(napiPlan.commands.includes("just desktop-build"));
    assert.ok(napiPlan.commands.includes("just desktop-test"));
    assert.ok(!napiPlan.commands.includes("just web-test"));
    assert.deepEqual(napiPlan.consentRequired, []);

    for (const file of [
        "crates/lemma-uniffi/uniffi.toml",
        "crates/lemma-uniffi-bindgen/src/main.rs",
    ]) {
        const uniffiPlan = selectChecks([file], DEPENDENTS);
        assert.ok(
            uniffiPlan.consentRequired.includes("just android-test"),
            file,
        );
        assert.ok(!uniffiPlan.commands.includes("just desktop-build"), file);
    }
});

void test("selectChecks rebuilds web and desktop when the wire generator changes", () => {
    const plan = selectChecks(["scripts/wire/gen-wire.ts"], DEPENDENTS);
    assert.ok(plan.commands.includes("just web-build"));
    assert.ok(plan.commands.includes("just desktop-build"));
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks checks the icons and Android when the generator or an icon drawable changes", () => {
    for (const file of [
        "scripts/icons/android-icons.ts",
        "android-native/src/main/res/drawable/icon_x.xml",
    ]) {
        const plan = selectChecks([file], DEPENDENTS);
        assert.ok(plan.commands.includes("just icons-check"), file);
        assert.deepEqual(
            plan.consentRequired,
            [
                "just android-lint-check",
                "just android-build",
                "just android-test",
            ],
            file,
        );
    }

    const brandPlan = selectChecks(
        ["android-native/src/main/res/drawable/brand_openai.xml"],
        DEPENDENTS,
    );
    assert.ok(!brandPlan.commands.includes("just icons-check"));
});

void test("selectChecks marks workspace Rust and Android checks as requiring consent", () => {
    const plan = selectChecks(
        ["Cargo.toml", "android-native/build.gradle.kts"],
        DEPENDENTS,
    );
    assert.deepEqual(plan.consentRequired, [
        "just rust-lint-check",
        "just rust-test",
        "just android-lint-check",
        "just android-build",
        "just android-test",
    ]);
});

void test("selectChecks includes glossary-check when glossary.yaml or docs change", () => {
    const plan = selectChecks(["docs/glossary/glossary.yaml"], DEPENDENTS);
    assert.ok(plan.commands.includes("just glossary-check"));
    assert.ok(plan.commands.includes("just docs-lint-check"));
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks includes glossary-check and client checks when i18n sources change", () => {
    const plan = selectChecks(["i18n/messages/provider.yaml"], DEPENDENTS);
    assert.ok(plan.commands.includes("just glossary-check"));
    assert.ok(plan.commands.includes("just features-check"));
    assert.ok(plan.commands.includes("just web-test"));
    assert.ok(plan.consentRequired.includes("just android-test"));
});

void test("selectChecks runs lemma-core checks when copy its tests read changes", () => {
    for (const file of ["failure.yaml", "modelFeature.yaml"]) {
        const plan = selectChecks([`i18n/messages/${file}`], DEPENDENTS);
        assert.ok(
            plan.commands.includes(
                "cargo clippy -p lemma-core --all-targets -- -D warnings",
            ),
            file,
        );
        assert.ok(
            plan.commands.includes("cargo nextest run -p lemma-core"),
            file,
        );
        assert.ok(plan.commands.includes("just web-test"), file);
    }

    const mixedPlan = selectChecks(
        ["i18n/messages/failure.yaml", "crates/lemma-session/src/session.rs"],
        DEPENDENTS,
    );
    assert.ok(
        mixedPlan.commands.includes(
            `cargo nextest run ${packages("lemma-core", "lemma-daemon", "lemma-engine", "lemma-napi", "lemma-session", "lemma-uniffi")}`,
        ),
    );

    const otherPlan = selectChecks(["i18n/messages/provider.yaml"], DEPENDENTS);
    assert.ok(!otherPlan.commands.includes("just rust-fmt-check"));
});

void test("selectChecks includes features-check when the catalog or code it is checked against changes", () => {
    for (const file of [
        "docs/features/README.md",
        "scripts/features/check-ownership.ts",
        "crates/lemma-core/src/wire/request.rs",
        "crates/lemma-surface/src/surface_input.rs",
        "crates/lemma-tool/src/builtin/shell_tool.rs",
        "web/src/features/agent/store.ts",
        "android-native/src/main/kotlin/io/github/mistvesper/lemma/App.kt",
        "e2e/journeys/web-journeys.spec.ts",
    ]) {
        const plan = selectChecks([file], DEPENDENTS);
        assert.ok(plan.commands.includes("just features-check"), file);
        assert.ok(!plan.consentRequired.includes("just features-check"), file);
    }
    for (const file of [
        "docs/testing.md",
        "crates/lemma-core/src/message.rs",
        "crates/lemma-tool/tests/shell.rs",
        "desktop/src/main.ts",
        "e2e/harness/fake-vendor.ts",
    ]) {
        const plan = selectChecks([file], DEPENDENTS);
        assert.ok(!plan.commands.includes("just features-check"), file);
    }
});

void test("selectChecks runs the docs checks when features.yaml changes", () => {
    const plan = selectChecks(["docs/features/features.yaml"], DEPENDENTS);
    assert.deepEqual(plan.commands, [
        "just glossary-check",
        "just features-check",
        "just docs-pairing-check",
        "just docs-lint-check",
        "just docs-refs-check",
    ]);
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks runs format checks across all TypeScript scopes when .oxfmtrc.json changes", () => {
    const plan = selectChecks([".oxfmtrc.json"], DEPENDENTS);
    assert.ok(plan.commands.includes("just web-fmt-check"));
    assert.ok(plan.commands.includes("just desktop-fmt-check"));
    assert.ok(plan.commands.includes("just scripts-fmt-check"));
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks runs the journeys and their static checks when e2e code changes", () => {
    const plan = selectChecks(["e2e/harness/fake-vendor.ts"], DEPENDENTS);
    assert.deepEqual(plan.commands, [
        "just e2e-fmt-check",
        "just e2e-lint-check",
        "just e2e-type-check",
        "just e2e-test",
        "just glossary-check",
        "just source-check",
        "just deadcode-check",
    ]);
    assert.deepEqual(plan.consentRequired, []);

    const shared = selectChecks(["tsconfig.base.json"], DEPENDENTS);
    assert.ok(shared.commands.includes("just e2e-type-check"));
    assert.ok(!shared.commands.includes("just e2e-test"));

    const docs = selectChecks(["e2e/README.md"], DEPENDENTS);
    assert.ok(docs.commands.includes("just docs-lint-check"));
    assert.ok(!docs.commands.includes("just e2e-test"));
});

void test("selectChecks ignores Markdown documentation files when selecting build checks", () => {
    const plan = selectChecks(
        ["crates/AGENTS.md", "android-native/AGENTS.md"],
        DEPENDENTS,
    );
    assert.ok(plan.commands.includes("just docs-lint-check"));
    assert.ok(plan.commands.includes("just glossary-check"));
    assert.ok(!plan.commands.includes("just rust-lint-check"));
    assert.ok(!plan.commands.includes("just rust-test"));
    assert.ok(!plan.commands.includes("just android-build"));
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks includes actions-lint-check when workflows, actions, arbitre config, or mise.toml change", () => {
    for (const file of [
        ".github/workflows/repo-ci.yml",
        ".github/actions/setup-android/action.yml",
        ".github/arbitre.yaml",
        "mise.toml",
    ]) {
        const plan = selectChecks([file], DEPENDENTS);
        assert.deepEqual(plan.commands, ["just actions-lint-check"], file);
        assert.deepEqual(plan.consentRequired, [], file);
    }
    for (const file of [
        "docs/development.md",
        "crates/lemma-core/src/message.rs",
        "web/src/ui/composites/Wordmark.tsx",
        "scripts/repo-check/check-plan.ts",
    ]) {
        const plan = selectChecks([file], DEPENDENTS);
        assert.ok(!plan.commands.includes("just actions-lint-check"), file);
    }
});

void test("selectChecks includes brand-check when brand scripts or design tokens change", () => {
    const scriptPlan = selectChecks(["scripts/brand/gen-brand.ts"], DEPENDENTS);
    assert.ok(scriptPlan.commands.includes("just brand-check"));
    assert.deepEqual(scriptPlan.consentRequired, []);

    const tokensPlan = selectChecks(["design/tokens.json"], DEPENDENTS);
    assert.ok(tokensPlan.commands.includes("just design-gen"));
    assert.ok(tokensPlan.commands.includes("just brand-check"));

    for (const file of [
        "design/README.md",
        "web/src/ui/composites/Wordmark.tsx",
        "web/tsconfig.base.json",
    ]) {
        const plan = selectChecks([file], DEPENDENTS);
        assert.ok(!plan.commands.includes("just brand-check"), file);
    }

    const nestedTsconfig = selectChecks(["web/tsconfig.base.json"], DEPENDENTS);
    assert.ok(!nestedTsconfig.commands.includes("just scripts-type-check"));
});
