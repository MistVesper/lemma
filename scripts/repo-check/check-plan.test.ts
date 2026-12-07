import assert from "node:assert/strict";
import test from "node:test";

import { selectChecks } from "./check-plan.ts";

void test("selectChecks cascades packages changes into web, desktop, source, and deadcode checks", () => {
    const plan = selectChecks([
        "packages/ui/src/components/composites/Wordmark.tsx",
    ]);
    assert.ok(plan.recipes.includes("packages-test"));
    assert.ok(plan.recipes.includes("web-test"));
    assert.ok(plan.recipes.includes("desktop-test"));
    assert.ok(plan.recipes.includes("source-check"));
    assert.ok(plan.recipes.includes("deadcode-check"));
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks marks workspace Rust and Android checks as requiring consent", () => {
    const plan = selectChecks(["proto/lemma/v1/session.proto"]);
    assert.ok(plan.recipes.includes("proto-build"));
    assert.ok(plan.consentRequired.includes("rust-lint-check"));
    assert.ok(plan.consentRequired.includes("mobile-android-test"));
});

void test("selectChecks includes glossary-check when glossary.yaml or docs change", () => {
    const plan = selectChecks(["docs/glossary/glossary.yaml"]);
    assert.ok(plan.recipes.includes("glossary-check"));
    assert.ok(plan.recipes.includes("docs-lint-check"));
    assert.deepEqual(plan.consentRequired, []);
});

void test("selectChecks includes glossary-check and client checks when i18n sources change", () => {
    const plan = selectChecks(["i18n/provider.yaml"]);
    assert.ok(plan.recipes.includes("glossary-check"));
    assert.ok(plan.recipes.includes("web-test"));
    assert.ok(plan.consentRequired.includes("mobile-android-test"));
});

void test("selectChecks runs format checks across all TypeScript scopes when .oxfmtrc.json changes", () => {
    const plan = selectChecks([".oxfmtrc.json"]);
    assert.ok(plan.recipes.includes("packages-fmt-check"));
    assert.ok(plan.recipes.includes("web-fmt-check"));
    assert.ok(plan.recipes.includes("desktop-fmt-check"));
    assert.ok(plan.recipes.includes("scripts-fmt-check"));
    assert.deepEqual(plan.consentRequired, []);
});
