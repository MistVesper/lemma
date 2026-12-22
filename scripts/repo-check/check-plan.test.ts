import assert from "node:assert/strict";
import test from "node:test";

import { selectChecks } from "./check-plan.ts";

const DEPENDENTS: Readonly<Record<string, readonly string[]>> = {
    "lemma-core": ["lemma-engine", "lemma-exec", "lemma-store"],
    "lemma-engine": ["lemma-daemon", "lemma-napi", "lemma-uniffi"],
    "lemma-exec": ["lemma-engine"],
    "lemma-store": ["lemma-engine"],
};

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

void test("selectChecks includes direct crate dependents in combined cargo commands", () => {
    const storePlan = selectChecks(
        ["crates/lemma-store/src/session.rs"],
        DEPENDENTS,
    );
    assert.ok(storePlan.commands.includes("just rust-fmt-check"));
    assert.ok(
        storePlan.commands.includes(
            "cargo clippy -p lemma-engine -p lemma-store --all-targets -- -D warnings",
        ),
    );
    assert.ok(
        storePlan.commands.includes(
            "cargo nextest run -p lemma-engine -p lemma-store",
        ),
    );
    assert.ok(!storePlan.commands.includes("just rust-lint-check"));
    assert.ok(!storePlan.commands.includes("just rust-test"));
    assert.ok(!storePlan.commands.includes("just dup-check"));
    assert.deepEqual(storePlan.consentRequired, []);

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

void test("selectChecks marks workspace Rust and Android checks as requiring consent", () => {
    const plan = selectChecks(["proto/lemma/v1/session.proto"], DEPENDENTS);
    assert.ok(plan.commands.includes("just proto-build"));
    assert.ok(plan.consentRequired.includes("just rust-lint-check"));
    assert.ok(plan.consentRequired.includes("just rust-test"));
    assert.ok(plan.consentRequired.includes("just mobile-android-test"));

    const cargoPlan = selectChecks(["Cargo.toml"], DEPENDENTS);
    assert.ok(cargoPlan.consentRequired.includes("just rust-lint-check"));
    assert.ok(cargoPlan.consentRequired.includes("just rust-test"));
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
    assert.ok(plan.commands.includes("just web-test"));
    assert.ok(plan.consentRequired.includes("just mobile-android-test"));
});

void test("selectChecks runs format checks across all TypeScript scopes when .oxfmtrc.json changes", () => {
    const plan = selectChecks([".oxfmtrc.json"], DEPENDENTS);
    assert.ok(plan.commands.includes("just web-fmt-check"));
    assert.ok(plan.commands.includes("just desktop-fmt-check"));
    assert.ok(plan.commands.includes("just scripts-fmt-check"));
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks ignores Markdown documentation files when selecting build checks", () => {
    const plan = selectChecks(
        ["crates/AGENTS.md", "mobile/AGENTS.md"],
        DEPENDENTS,
    );
    assert.ok(plan.commands.includes("just docs-lint-check"));
    assert.ok(plan.commands.includes("just glossary-check"));
    assert.ok(!plan.commands.includes("just rust-lint-check"));
    assert.ok(!plan.commands.includes("just rust-test"));
    assert.ok(!plan.commands.includes("just mobile-android-build"));
    assert.deepEqual(plan.consentRequired, []);
});
