import assert from "node:assert/strict";
import test from "node:test";

import type { MessageText } from "./message-entry.ts";
import { checkStyle } from "./message-style.ts";

interface StyleCase {
    key: string;
    en?: MessageText;
    zh?: MessageText;
}

interface RejectedCase extends StyleCase {
    error: string;
}

const FULL_WIDTH =
    "zh: must use full-width punctuation beside Chinese characters";
const SPACING =
    "zh: must put one space between Chinese characters and Latin letters, digits, or parameters";
const FIELD_START =
    "zh: must start with {field} directly followed by a Chinese character";
const NEXT_STEP = "en: must start the next step as a new sentence";

const rejected: Record<string, RejectedCase[]> = {
    periods: [
        {
            key: "a.urlDesc",
            en: "Appended to the base URL",
            zh: "拼接在接口地址之后。",
            error: 'en: must end with "."',
        },
        {
            key: "a.deleteDescription",
            en: "All files will be deleted.",
            zh: "所有文件会一并删除",
            error: 'zh: must end with "。"',
        },
        {
            key: "a.tool.desc",
            en: "Allows tools",
            zh: "允许工具。",
            error: 'en: must end with "."',
        },
        {
            key: "a.linkWarning",
            en: "Opens a website",
            zh: "即将访问网站。",
            error: 'en: must end with "."',
        },
        {
            key: "a.failed",
            en: "It failed. Try again",
            error: 'en: must end with "."',
        },
        {
            key: "a.empty",
            en: "No models yet.",
            error: 'en: must not end with "."',
        },
        {
            key: "a.empty",
            zh: "暂无模型。",
            error: 'zh: must not end with "。"',
        },
        {
            key: "a.count",
            en: { one: "{count} model.", other: "{count} models" },
            error: 'en.one: must not end with "."',
        },
    ],
    placeholders: [
        ...["Enter a name", "Type a name", "Input a name"].map((en) => ({
            key: "a.namePlaceholder",
            en,
            error: "en: must show an example or a noun instead of a command",
        })),
        ...["请填写名称", "输入名称"].map((zh) => ({
            key: "a.namePlaceholder",
            zh,
            error: "zh: must show an example or a noun instead of a command",
        })),
    ],
    "failure sentences": [
        {
            key: "failure.reason.timeout",
            en: "The request timed out, try again",
            error: NEXT_STEP,
        },
        {
            key: "failure.client.offline",
            en: "Connection failed, check the network",
            error: NEXT_STEP,
        },
    ],
    ellipses: [
        {
            key: "a.loading",
            en: "Loading...",
            error: 'en: must use "…" for an ellipsis',
        },
        {
            key: "a.loading",
            zh: "正在加载...",
            error: 'zh: must use "…" for an ellipsis',
        },
    ],
    tone: [
        {
            key: "a.wait",
            en: "Please wait",
            error: 'en: must not contain "Please"',
        },
        { key: "a.oops", en: "Oops", error: 'en: must not contain "Oops"' },
        {
            key: "a.apology",
            en: "Sorry",
            error: 'en: must not contain "Sorry"',
        },
        { key: "a.key", zh: "您的密钥", error: 'zh: must not contain "您"' },
        {
            key: "a.run",
            zh: "正在进行检查",
            error: 'zh: must not contain "进行"',
        },
        {
            key: "a.retry",
            zh: "请重试",
            error: 'zh: must not contain "请" outside failure and recovery texts',
        },
        {
            key: "failure.reason.limit",
            zh: "请稍候，请重试",
            error: 'zh: must contain "请" at most once',
        },
    ],
    "sentence case": [
        {
            key: "a.verb",
            en: "read {target}",
            error: 'en: must capitalize the first word of "read {target}"',
        },
        {
            key: "a.hint",
            en: "It failed. try again.",
            error: 'en: must capitalize the first word of "try again."',
        },
        {
            key: "a.healed",
            en: "Failed · fixed later",
            error: 'en: must capitalize the first word of "fixed later"',
        },
        {
            key: "a.providers",
            en: "AI Providers",
            error: 'en: must use sentence case; "Providers" is not a listed proper noun',
        },
        {
            key: "a.search",
            en: "Web Search",
            error: 'en: must use sentence case; "Search" is not a listed proper noun',
        },
        {
            key: "a.namePlaceholder",
            en: "name",
            error: 'en: must capitalize the first word of "name"',
        },
    ],
    "Chinese punctuation": [",", ";", ":", "!", "?"].map((mark) => ({
        key: "a.failed",
        zh: `连接失败${mark}稍后重试`,
        error: FULL_WIDTH,
    })),
    "Latin spacing": [
        { key: "a.key", zh: "添加API 密钥", error: SPACING },
        { key: "a.key", zh: "添加 API密钥", error: SPACING },
        { key: "a.key", zh: "添加  API 密钥", error: SPACING },
        { key: "a.days", zh: "近7 天", error: SPACING },
        { key: "a.remove", zh: "移除{name}", error: SPACING },
        { key: "a.help", zh: "{name}说明", error: SPACING },
        {
            key: "failure.rule.required",
            zh: "{field} 不能为空",
            error: FIELD_START,
        },
        { key: "failure.rule.required", zh: "不能为空", error: FIELD_START },
        { key: "failure.rule.malformed", zh: "{field}不是URL", error: SPACING },
    ],
};

const accepted: Record<string, StyleCase[]> = {
    periods: [
        {
            key: "a.urlDesc",
            en: "Appended to the base URL.",
            zh: "拼接在接口地址之后。",
        },
        { key: "a.failed", en: "It failed. Try again.", zh: "失败，稍后重试" },
        { key: "a.deleteTitle", en: "Delete provider?", zh: "删除服务商？" },
        {
            key: "a.count",
            en: { one: "{count} model", other: "{count} models" },
            zh: { other: "{count} 个模型" },
        },
    ],
    placeholders: [
        {
            key: "session.inputPlaceholder",
            en: "Type a message…",
            zh: "输入消息…",
        },
        {
            key: "a.stopPlaceholder",
            en: "Press Enter to add",
            zh: "按 Enter 添加",
        },
    ],
    "failure sentences": [
        {
            key: "failure.reason.unreachable",
            en: "Can't reach it. Check the network, proxy, and base URL.",
            zh: "无法连接，请检查网络",
        },
    ],
    ellipses: [{ key: "a.loading", en: "Loading…", zh: "正在加载…" }],
    tone: [
        { key: "a.path", en: "Request path", zh: "请求路径" },
        {
            key: "failure.reason.rejected",
            en: "Request rejected",
            zh: "服务商拒绝了请求，请查看详情",
        },
        {
            key: "common.engineFailureHint",
            en: "Restart Lemma",
            zh: "请重新启动 Lemma",
        },
    ],
    "sentence case": [
        ...["sk-…", "open-ai", "gpt-5.4"].map((en) => ({
            key: "a.keyPlaceholder",
            en,
        })),
        { key: "a.tokens", en: "{input} in · {output} out" },
        { key: "a.hint", en: "Select a question · Select a reply" },
        { key: "a.name", en: "Uses Google Search and OpenAI Responses" },
        { key: "a.name", en: "Chat Completions" },
        { key: "a.path", en: "Replaces \\{model\\} in the vendor's API path" },
    ],
    "Chinese punctuation": [
        { key: "a.failed", zh: "连接失败：稍后重试" },
        { key: "a.url", zh: "地址 https://a.dev" },
    ],
    "Latin spacing": [
        { key: "a.remove", zh: "移除 {name}" },
        { key: "a.auto", zh: "自动（{name}）" },
        {
            key: "a.pathDesc",
            en: "Text.",
            zh: "地址之后。\\{model\\} 会替换为模型 ID。",
        },
        { key: "failure.rule.required", zh: "{field}不能为空" },
    ],
};

function check({ key, en = "Text", zh = "文案" }: StyleCase): void {
    checkStyle(
        {
            keyPath: key.split("."),
            platforms: ["web", "android"],
            params: {},
            en,
            zh,
        },
        "fixture.yaml",
    );
}

for (const [rule, cases] of Object.entries(rejected)) {
    void test(`rejects texts that break the rule on ${rule}`, () => {
        for (const { error, ...style } of cases) {
            assert.throws(() => check(style), {
                message: `fixture.yaml: ${style.key}.${error}`,
            });
        }
    });
}

for (const [rule, cases] of Object.entries(accepted)) {
    void test(`accepts texts that follow the rule on ${rule}`, () => {
        for (const style of cases) {
            assert.doesNotThrow(() => check(style));
        }
    });
}
