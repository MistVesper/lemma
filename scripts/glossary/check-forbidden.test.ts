import assert from "node:assert/strict";
import test from "node:test";

import { ROOT_DIR } from "../shared/repository.ts";
import {
    buildForbiddenRules,
    checkForbiddenInText,
    checkForbiddenTerms,
} from "./check-forbidden.ts";
import { readGlossary } from "./glossary.ts";

void test("checkForbiddenTerms finds no violations in the repository", () => {
    const glossary = readGlossary();
    assert.deepEqual(checkForbiddenTerms(glossary, ROOT_DIR), []);
});

void test("checkForbiddenInText catches forbidden prose while ignoring code and approved compounds", () => {
    const { rules, approvedZh } = buildForbiddenRules(readGlossary());
    const markdown = [
        "这里写了一段设计令牌与工具提示的正常说明。",
        "在代码里保留 `API key` 与 `Base URL` 不会误报。",
        "```yaml",
        "en: 对话 分叉 预定义 供应商 Web 后端",
        "```",
        "正文里误用了对话与分叉。",
        "正文里误用了 API key 与 Web 后端。",
    ].join("\n");

    const hits = checkForbiddenInText(markdown, rules, approvedZh, true);
    assert.deepEqual(
        hits.map((hit) => `${hit.line}:${hit.forbid}->${hit.zh}`),
        [
            "6:分叉->分支",
            "6:对话->会话",
            "7:API key->API 密钥",
            "7:Web 后端->网页搜索与抓取后端",
        ],
    );
});

void test("checkForbiddenInText checks plain UI strings without stripping markdown", () => {
    const { rules, approvedZh } = buildForbiddenRules(readGlossary());
    const hits = checkForbiddenInText(
        "请填写 Base URL 并保存预定义服务商的 API key。",
        rules,
        approvedZh,
        false,
    );
    assert.deepEqual(
        hits.map((hit) => hit.forbid),
        ["API key", "Base URL", "预定义"],
    );
});
