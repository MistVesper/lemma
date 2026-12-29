import assert from "node:assert/strict";
import test from "node:test";

import { checkSourceFile } from "./source-file-rules.ts";

function runCheckResult(
    file: string,
    text: string,
    isTest = false,
    strict = false,
): { problems: string[]; warnings: string[] } {
    const problems: string[] = [];
    const warnings: string[] = [];
    checkSourceFile(file, text, isTest, new Set(), strict, problems, warnings);
    return { problems, warnings };
}

function runCheck(file: string, text: string, isTest = false): string[] {
    return runCheckResult(file, text, isTest, false).problems;
}

void test("checkSourceFile rejects catch-all module names while allowing Rust integration common/mod.rs", () => {
    assert.equal(
        runCheck("web/src/features/session/utils.ts", "export const x = 1;\n")
            .length,
        1,
    );
    assert.equal(
        runCheck(
            "crates/lemma-engine/tests/common/mod.rs",
            "pub fn setup() {}\n",
            true,
        ).length,
        0,
    );
});

void test("checkSourceFile accepts a standalone spec only among the e2e journeys", () => {
    const spec = "export const journey = 1;\n";
    assert.deepEqual(
        runCheck("e2e/journeys/sample-journeys.spec.ts", spec, true),
        [],
    );
    for (const file of [
        "e2e/harness/sample-journeys.spec.ts",
        "web/src/store/sample-journeys.spec.ts",
    ]) {
        assert.deepEqual(runCheck(file, spec, true), [
            `${file}: a test sits beside the module it tests (sample-journeys.ts)`,
        ]);
    }
});

void test("checkSourceFile rejects mod.rs inside Rust src directories", () => {
    const problems = runCheck(
        "crates/lemma-core/src/foo/mod.rs",
        "pub struct Foo;\n",
    );
    assert.ok(problems.some((p) => p.includes("instead of mod.rs")));
});

void test("checkSourceFile excludes trailing Rust #[cfg(test)] mod tests and applies soft/hard line limits", () => {
    const prod = "pub fn f() {}\n".repeat(300);
    const unitTests = `\n#[cfg(test)]\nmod tests {\n${"    #[test]\n    fn ok() {}\n".repeat(20)}}\n`;
    assert.deepEqual(
        runCheckResult("crates/lemma-core/src/sample.rs", prod + unitTests),
        { problems: [], warnings: [] },
    );

    const overSoft = "pub fn f() {}\n".repeat(301);
    const softDefault = runCheckResult(
        "crates/lemma-core/src/sample.rs",
        overSoft + unitTests,
    );
    assert.deepEqual(softDefault.problems, []);
    assert.ok(
        softDefault.warnings.some((w) =>
            w.includes("301 lines, over the 300-line soft target"),
        ),
    );

    const softStrict = runCheckResult(
        "crates/lemma-core/src/sample.rs",
        overSoft + unitTests,
        false,
        true,
    );
    assert.deepEqual(softStrict.warnings, []);
    assert.ok(
        softStrict.problems.some((p) =>
            p.includes("301 lines, over the 300-line limit"),
        ),
    );

    const atHard = "pub fn f() {}\n".repeat(500);
    assert.deepEqual(
        runCheckResult("crates/lemma-core/src/sample.rs", atHard + unitTests)
            .problems,
        [],
    );

    const overHard = "pub fn f() {}\n".repeat(501);
    assert.ok(
        runCheckResult(
            "crates/lemma-core/src/sample.rs",
            overHard + unitTests,
        ).problems.some((p) =>
            p.includes("501 lines, over the 500-line limit"),
        ),
    );
});

void test("checkSourceFile rejects deferred work and debug probe markers", () => {
    const marker = ["// T", "ODO: remove later\nexport const a = 1;\n"].join(
        "",
    );
    const probe = [
        'const tag = "[D',
        'EBUG-1]";\nexport const b = tag;\n',
    ].join("");
    assert.equal(runCheck("scripts/shared/sample.ts", marker).length, 1);
    assert.equal(runCheck("scripts/shared/sample.ts", probe).length, 1);
});

void test("checkSourceFile requires oxlint-disable comments to include a -- reason", () => {
    assert.equal(
        runCheck(
            "web/src/store/sample.ts",
            "// oxlint-disable-next-line no-console\nexport const x = 1;\n",
        ).length,
        1,
    );
    assert.equal(
        runCheck(
            "web/src/store/sample.ts",
            "// oxlint-disable-next-line no-console -- CLI bridge\nexport const x = 1;\n",
        ).length,
        0,
    );
});

void test("checkSourceFile rejects className and style props on feature and composite components while allowing ui primitives", () => {
    const withClassName =
        "export function Card({ className }: { className?: string }) { return <div>{className}</div>; }\n";
    assert.ok(
        runCheck(
            "web/src/features/agent/components/Card.tsx",
            withClassName,
        ).some((p) => p.includes("className or style")),
    );
    assert.ok(
        runCheck("web/src/ui/composites/Card.tsx", withClassName).some((p) =>
            p.includes("className or style"),
        ),
    );
    assert.deepEqual(
        runCheck("web/src/ui/primitives/Card.tsx", withClassName),
        [],
    );
});

void test("checkSourceFile rejects re-export-only barrels in web/src/ui and web/src/features", () => {
    const barrel = 'export { Button } from "./primitives/button";\n';
    for (const file of [
        "web/src/ui/index.ts",
        "web/src/features/agent/index.ts",
    ]) {
        assert.ok(
            runCheck(file, barrel).some((p) =>
                p.includes("re-export-only module"),
            ),
        );
    }
});

void test("checkSourceFile enforces Kotlin lowercase package names and private backing properties", () => {
    const badPkg =
        "package io.github.mistvesper.lemma.ui_session\nclass Sample\n";
    assert.ok(
        runCheck("android-native/src/main/kotlin/Sample.kt", badPkg).some((p) =>
            p.includes("package name"),
        ),
    );

    const badUnderscore =
        "package io.github.mistvesper.lemma\nclass Sample { val _state = 1 }\n";
    assert.ok(
        runCheck(
            "android-native/src/main/kotlin/Sample.kt",
            badUnderscore,
        ).some((p) => p.includes("underscore")),
    );

    const goodBacking =
        "package io.github.mistvesper.lemma\nclass Sample { private val _state = 1\n val state get() = _state }\n";
    assert.deepEqual(
        runCheck("android-native/src/main/kotlin/Sample.kt", goodBacking),
        [],
    );
});
