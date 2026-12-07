import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import type { TestContext } from "node:test";

import {
    createTranslator,
    extractFencedCode,
    extractTerminology,
    restoreFencedCode,
    spanProblems,
} from "./chat-translator.ts";

const TEXT = [
    "Before",
    "",
    "```rust",
    "let x = 1;",
    "```",
    "",
    "- item",
    "",
    "    ~~~~",
    "    ``` inside",
    "    ~~~~",
    "",
    "After",
].join("\n");

void test("puts fenced code back where its placeholder stands", () => {
    const { text, blocks } = extractFencedCode(TEXT);
    assert.equal(blocks.length, 2);
    assert.ok(!text.includes("let x"), "the code is out of the text");
    assert.equal(restoreFencedCode(text, blocks), TEXT);
});

void test("takes an unclosed fence to run to the end of the text", () => {
    const { text, blocks } = extractFencedCode("Before\n```\ncode");
    assert.equal(text, "Before\n[[CODE_BLOCK_0]]");
    assert.deepEqual(blocks, ["```\ncode"]);
});

void test("rejects a translation that dropped, repeated, or invented a placeholder", () => {
    const blocks = ["```\ncode\n```"];
    assert.throws(() => restoreFencedCode("no placeholder", blocks), /0 of 1/u);
    assert.throws(
        () => restoreFencedCode("[[CODE_BLOCK_0]] [[CODE_BLOCK_0]]", blocks),
        /unexpected/u,
    );
    assert.throws(
        () => restoreFencedCode("[[CODE_BLOCK_0]] [[CODE_BLOCK_1]]", blocks),
        /unexpected/u,
    );
});

void test("reports inline code and URLs that differ between source and translation", () => {
    const source =
        "Call `run()` with ``a ` b``, see https://example.com/a?b=1.";
    assert.deepEqual(
        spanProblems(
            source,
            "用 ``a ` b`` 调用 `run()`，见 https://example.com/a?b=1。",
        ),
        [],
    );
    assert.deepEqual(
        spanProblems(source, "调用 `运行()`，见 https://example.com/a"),
        [
            "translation lost `run()`",
            "translation lost ``a ` b``",
            "translation lost https://example.com/a?b=1",
            "translation added `运行()`",
            "translation added https://example.com/a",
        ],
    );
});

const modelReply = (content: string): Response =>
    Response.json({
        choices: [{ message: { content }, finish_reason: "stop" }],
    });

function translatorReplying(context: TestContext, translations: string[]) {
    const remaining = [...translations];
    context.mock.method(
        globalThis,
        "fetch",
        (_url: string, init: RequestInit) => {
            const request = typeof init.body === "string" ? init.body : "";
            if (request.includes("Name the language")) {
                const han = /\p{Script=Han}/u.test(request);
                return Promise.resolve(modelReply(han ? "zh" : "en"));
            }
            return Promise.resolve(modelReply(remaining.shift() ?? ""));
        },
    );
    return createTranslator({
        baseUrl: "https://model.test",
        model: "model",
        apiKey: "key",
    });
}

void test("retries an English translation that comes back in Chinese", async (context) => {
    const translator = translatorReplying(context, ["测试", "Test"]);
    assert.equal(await translator.translate("测试", "en"), "Test");
});

void test("rejects an English translation that stays Chinese after a retry", async (context) => {
    const translator = translatorReplying(context, ["测试", "测试"]);
    await assert.rejects(
        translator.translate("测试", "en"),
        /came back in Chinese/u,
    );
});

void test("extractTerminology reads the glossary rules and createTranslator injects them into prompts", async (context) => {
    const glossaryDoc = fs.readFileSync(
        path.resolve(import.meta.dirname, "../../docs/glossary/README.zh.md"),
        "utf8",
    );
    const terminology = extractTerminology(glossaryDoc);
    assert.ok(terminology.startsWith("## 术语译法"));
    assert.ok(terminology.includes("| agent | 智能体 | 代理 |"));
    assert.equal(extractTerminology("# Empty"), "");

    let capturedBody = "";
    context.mock.method(
        globalThis,
        "fetch",
        (_url: string, init: RequestInit) => {
            capturedBody = typeof init.body === "string" ? init.body : "";
            return Promise.resolve(modelReply("智能体服务商"));
        },
    );
    const translator = createTranslator(
        { baseUrl: "https://model.test", model: "model", apiKey: "key" },
        terminology,
    );
    assert.equal(
        await translator.translate("Agent provider", "zh"),
        "智能体服务商",
    );
    assert.ok(capturedBody.includes("Follow the project's terminology rules"));
    assert.ok(capturedBody.includes("| agent | 智能体 | 代理 |"));
});
