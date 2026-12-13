import assert from "node:assert/strict";
import test from "node:test";

import { checkSourceFile } from "./source-file-rules.ts";

function runCheck(file: string, text: string, isTest = false): string[] {
    const problems: string[] = [];
    checkSourceFile(file, text, isTest, new Set(), problems);
    return problems;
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

void test("checkSourceFile rejects mod.rs inside Rust src directories", () => {
    const problems = runCheck(
        "crates/lemma-core/src/foo/mod.rs",
        "pub struct Foo;\n",
    );
    assert.ok(problems.some((p) => p.includes("instead of mod.rs")));
});

void test("checkSourceFile excludes trailing Rust #[cfg(test)] mod tests from the line limit", () => {
    const prod = "pub fn f() {}\n".repeat(300);
    const unitTests = `\n#[cfg(test)]\nmod tests {\n${"    #[test]\n    fn ok() {}\n".repeat(20)}}\n`;
    assert.deepEqual(
        runCheck("crates/lemma-core/src/sample.rs", prod + unitTests),
        [],
    );

    const overProd = "pub fn f() {}\n".repeat(301);
    assert.ok(
        runCheck(
            "crates/lemma-core/src/sample.rs",
            overProd + unitTests,
        ).some((p) => p.includes("301 lines, over the 300-line limit")),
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

void test("checkSourceFile enforces Kotlin lowercase package names and private backing properties", () => {
    const badPkg =
        "package io.github.mistvesper.lemma.ui_session\nclass Sample\n";
    assert.ok(
        runCheck("mobile/shared/src/androidMain/kotlin/Sample.kt", badPkg).some(
            (p) => p.includes("package name"),
        ),
    );

    const badUnderscore =
        "package io.github.mistvesper.lemma\nclass Sample { val _state = 1 }\n";
    assert.ok(
        runCheck(
            "mobile/shared/src/androidMain/kotlin/Sample.kt",
            badUnderscore,
        ).some((p) => p.includes("underscore")),
    );

    const goodBacking =
        "package io.github.mistvesper.lemma\nclass Sample { private val _state = 1\n val state get() = _state }\n";
    assert.deepEqual(
        runCheck("mobile/shared/src/androidMain/kotlin/Sample.kt", goodBacking),
        [],
    );
});
