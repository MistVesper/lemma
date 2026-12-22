import assert from "node:assert/strict";
import test from "node:test";

import { selectChecks } from "./check-plan.ts";

void test("selectChecks cascades web/src/ui changes into web, desktop, source, and deadcode checks", () => {
    const plan = selectChecks(["web/src/ui/composites/Wordmark.tsx"]);
    assert.ok(plan.commands.includes("just web-test"));
    assert.ok(plan.commands.includes("just desktop-build"));
    assert.ok(plan.commands.includes("just source-check"));
    assert.ok(!plan.commands.includes("just dup-check"));
    assert.ok(plan.commands.includes("just deadcode-check"));
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks targets single Rust crates without requiring workspace consent", () => {
    const plan = selectChecks([
        "crates/lemma-engine/src/agent.rs",
        "crates/lemma-core/src/endpoint.rs",
    ]);
    assert.ok(plan.commands.includes("just rust-fmt-check"));
    assert.ok(
        plan.commands.includes(
            "cargo clippy -p lemma-core --all-targets -- -D warnings",
        ),
    );
    assert.ok(plan.commands.includes("cargo nextest run -p lemma-core"));
    assert.ok(
        plan.commands.includes(
            "cargo clippy -p lemma-engine --all-targets -- -D warnings",
        ),
    );
    assert.ok(plan.commands.includes("cargo nextest run -p lemma-engine"));
    assert.ok(!plan.commands.includes("just rust-lint-check"));
    assert.ok(!plan.commands.includes("just rust-test"));
    assert.ok(!plan.commands.includes("just dup-check"));
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks marks workspace Rust and Android checks as requiring consent", () => {
    const plan = selectChecks(["proto/lemma/v1/session.proto"]);
    assert.ok(plan.commands.includes("just proto-build"));
    assert.ok(plan.consentRequired.includes("just rust-lint-check"));
    assert.ok(plan.consentRequired.includes("just rust-test"));
    assert.ok(plan.consentRequired.includes("just mobile-android-test"));

    const cargoPlan = selectChecks(["Cargo.toml"]);
    assert.ok(cargoPlan.consentRequired.includes("just rust-lint-check"));
    assert.ok(cargoPlan.consentRequired.includes("just rust-test"));
});

void test("selectChecks includes glossary-check when glossary.yaml or docs change", () => {
    const plan = selectChecks(["docs/glossary/glossary.yaml"]);
    assert.ok(plan.commands.includes("just glossary-check"));
    assert.ok(plan.commands.includes("just docs-lint-check"));
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks includes glossary-check and client checks when i18n sources change", () => {
    const plan = selectChecks(["i18n/messages/provider.yaml"]);
    assert.ok(plan.commands.includes("just glossary-check"));
    assert.ok(plan.commands.includes("just web-test"));
    assert.ok(plan.consentRequired.includes("just mobile-android-test"));
});

void test("selectChecks runs format checks across all TypeScript scopes when .oxfmtrc.json changes", () => {
    const plan = selectChecks([".oxfmtrc.json"]);
    assert.ok(plan.commands.includes("just web-fmt-check"));
    assert.ok(plan.commands.includes("just desktop-fmt-check"));
    assert.ok(plan.commands.includes("just scripts-fmt-check"));
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks ignores Markdown documentation files when selecting build checks", () => {
    const plan = selectChecks(["crates/AGENTS.md", "mobile/AGENTS.md"]);
    assert.ok(plan.commands.includes("just docs-lint-check"));
    assert.ok(plan.commands.includes("just glossary-check"));
    assert.ok(!plan.commands.includes("just rust-lint-check"));
    assert.ok(!plan.commands.includes("just rust-test"));
    assert.ok(!plan.commands.includes("just mobile-android-build"));
    assert.deepEqual(plan.consentRequired, []);
});
