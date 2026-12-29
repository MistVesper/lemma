import assert from "node:assert/strict";
import test from "node:test";

import { checkFileName } from "./source-name-rules.ts";

function check(
    file: string,
    text = "",
    isTest = false,
    isScript = /\.(?:[cm]?[jt]s|[jt]sx)$/u.test(file),
): string[] {
    const problems: string[] = [];
    checkFileName(file, text, isTest, isScript, problems);
    return problems;
}

void test("checkFileName enforces snake_case for Rust files and kebab-case binaries under src/bin", () => {
    assert.deepEqual(check("crates/lemma-core/src/session_event.rs"), []);
    assert.deepEqual(check("crates/lemma-core/src/bin/export-wire.rs"), []);
    assert.deepEqual(check("crates/lemma-core/src/bin/export_wire.rs"), []);

    for (const bad of [
        "crates/lemma-core/src/session-event.rs",
        "crates/lemma-core/src/sessionEvent.rs",
        "crates/lemma-core/src/bin/ExportWire.rs",
    ]) {
        assert.deepEqual(
            check(bad),
            [`${bad}: file name must be snake_case`],
            bad,
        );
    }
});

void test("checkFileName enforces PascalCase for Kotlin files", () => {
    assert.deepEqual(
        check("android-native/src/main/kotlin/SessionScreen.kt"),
        [],
    );
    for (const bad of [
        "android-native/src/main/kotlin/session_screen.kt",
        "android-native/src/main/kotlin/sessionScreen.kt",
        "android-native/src/main/kotlin/session-screen.kt",
    ]) {
        assert.deepEqual(
            check(bad),
            [`${bad}: file name must be PascalCase`],
            bad,
        );
    }
});

void test("checkFileName enforces PascalCase component files and matching exports for TypeScript", () => {
    assert.deepEqual(
        check("web/src/ui/SessionCard.ts", "export const x = 1;\n"),
        [
            "web/src/ui/SessionCard.ts: a PascalCase name is reserved for component files (.tsx)",
        ],
    );

    const file = "web/src/ui/SessionCard.tsx";
    for (const valid of [
        "export function SessionCard() { return null; }\n",
        "export default function SessionCard() { return null; }\n",
        "export const SessionCard = () => null;\n",
        "export class SessionCard {}\n",
        "function SessionCard() { return null; }\nexport { SessionCard };\n",
    ]) {
        assert.deepEqual(check(file, valid), [], valid);
    }

    assert.deepEqual(check(file, "export function OtherCard() {}\n"), [
        `${file}: a component file must export a component named SessionCard`,
    ]);

    assert.deepEqual(
        check(
            "web/src/ui/SessionCard.test.tsx",
            "import { test } from 'vitest';\n",
            true,
        ),
        [],
    );
});

void test("checkFileName enforces hook camelCase and kebab-case script names", () => {
    assert.deepEqual(check("web/src/features/agent/useSession.ts"), []);
    assert.deepEqual(check("web/src/features/agent/session-label.ts"), []);
    assert.deepEqual(
        check("android-native/build.gradle.kts", "", false, false),
        [],
    );

    assert.deepEqual(check("web/src/features/agent/use-session.ts"), [
        "web/src/features/agent/use-session.ts: a hook file is named after its hook in camelCase (useThing.ts)",
    ]);

    for (const bad of [
        "web/src/features/agent/sessionLabel.ts",
        "web/src/features/agent/session_label.ts",
    ]) {
        assert.deepEqual(
            check(bad),
            [
                `${bad}: file name must be kebab-case, useThing for a hook, or PascalCase for a component`,
            ],
            bad,
        );
    }
});
