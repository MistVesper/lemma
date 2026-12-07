import assert from "node:assert/strict";
import test from "node:test";

import { ROOT_DIR } from "../shared/repository.ts";
import {
    checkGlossaryAnchors,
    parseGlossary,
    readGlossary,
} from "./glossary.ts";
import {
    renderGlossaryMarkdown,
    terminologyMatches,
} from "./render-glossary.ts";

void test("readGlossary loads docs/glossary/glossary.yaml and validates all repo anchors", () => {
    const glossary = readGlossary();
    assert.ok(glossary.sections.length >= 5);
    assert.equal(glossary.terminology.length, 4);
    assert.deepEqual(checkGlossaryAnchors(glossary, ROOT_DIR), []);
});

void test("checkGlossaryAnchors reports missing repository anchor paths", () => {
    const glossary = parseGlossary({
        sections: [
            {
                id: "sample",
                title: { en: "Sample", zh: "示例" },
                entries: [
                    {
                        en: "ghost",
                        zh: "幽灵",
                        anchors: ["crates/shared/does-not-exist/src/lib.rs"],
                        def: { en: "Missing.", zh: "缺失。" },
                    },
                ],
            },
        ],
        terminology: [
            {
                id: "abbreviations",
                title: { en: "Abbreviations", zh: "缩写类" },
                entries: [{ en: "API", zh: "API" }],
            },
        ],
    });
    const problems = checkGlossaryAnchors(glossary, ROOT_DIR);
    assert.equal(problems.length, 1);
    assert.equal(problems[0]?.includes("does-not-exist"), true);
});

void test("renderGlossaryMarkdown projects domain terms into terminology tables and terminologyMatches", () => {
    const glossary = readGlossary();
    const enDoc = renderGlossaryMarkdown(glossary, "en");
    const zhDoc = renderGlossaryMarkdown(glossary, "zh");
    assert.ok(enDoc.includes("| **turn** | turn |"));
    assert.ok(
        enDoc.includes(
            "| predefined provider | 预定义 provider | 内置 provider |",
        ),
    );
    assert.ok(zhDoc.includes("| **预定义 provider** | predefined provider |"));
    assert.ok(zhDoc.includes("| provider | 服务商 | 供应商、提供商 |"));

    const briefRows = terminologyMatches(
        glossary,
        "A predefined provider seals its key per session.",
        "en",
    );
    assert.ok(briefRows.includes("| predefined provider | 预定义 provider |"));
    assert.ok(briefRows.includes("| session | 会话 | 对话 |"));
    assert.equal(
        terminologyMatches(glossary, "Unrelated sentence.", "en"),
        "No listed term occurs in the changed text.",
    );
});
