import { expect, it } from "vitest";

import { brandFallback, modelBrand } from "./model-brand";

const PROXY = "https://proxy.example.com/v1";

it.each([
    ["anthropic", "claude-opus-5", "claude"],
    ["google", "gemini-3-pro", "gemini"],
    ["glm", "glm-5", "zhipu"],
    ["deepseek", "gpt-oss", "deepseek"],
])("uses the declared vendor %s first", (vendor, id, brand) => {
    expect(modelBrand({ id, vendor }, "https://api.openai.com/v1")).toBe(brand);
});

it.each([
    ["Claude-Sonnet-5", "claude"],
    ["gemini-2.5-flash", "gemini"],
    ["deepseek-chat", "deepseek"],
    ["zhipu/glm-4.6", "zhipu"],
    ["z-ai/glm-5", "zhipu"],
    ["moonshot-v1-8k", "kimi"],
    ["qwen3-max", "qwen"],
    ["accounts/fireworks/models/qwen3-235b", "qwen"],
    ["gpt-5.4", "openai"],
    ["o3-mini", "openai"],
    ["relay/o3-mini", "openai"],
])("recognizes the vendor %s names before the endpoint", (id, brand) => {
    expect(modelBrand({ id, vendor: "" }, "https://api.deepseek.com")).toBe(
        brand,
    );
});

it.each([
    ["https://api.openai.com/v1", "openai"],
    ["https://api.anthropic.com", "claude"],
    ["https://generativelanguage.googleapis.com", "gemini"],
    ["https://api.deepseek.com/v1", "deepseek"],
    ["https://open.bigmodel.cn/api/paas/v4", "zhipu"],
    ["https://api.z.ai/api/paas/v4", "zhipu"],
    ["https://api.moonshot.cn/v1", "kimi"],
    ["https://api.moonshot.ai/v1", "kimi"],
    ["https://dashscope.aliyuncs.com/compatible-mode/v1", "qwen"],
    ["https://dashscope-intl.aliyuncs.com/compatible-mode/v1", "qwen"],
])("falls back to the vendor behind %s", (baseUrl, brand) => {
    expect(modelBrand({ id: "custom-1", vendor: "" }, baseUrl)).toBe(brand);
});

it.each([PROXY, "https://notz.ai", "https://api.openai.com.evil.dev", "", "x"])(
    "leaves an unknown model at %j without a brand",
    (baseUrl) => {
        expect(
            modelBrand({ id: "mistral-large", vendor: "mistral" }, baseUrl),
        ).toBeUndefined();
    },
);

it("takes the fallback letter from the name, else the last segment of the ID", () => {
    expect(brandFallback({ id: "org/llama-4", name: "Meta Llama" })).toBe(
        "Meta Llama",
    );
    expect(brandFallback({ id: "org/llama-4", name: "org/llama-4" })).toBe(
        "llama-4",
    );
    expect(brandFallback({ id: "llama-4", name: " " })).toBe("llama-4");
});
