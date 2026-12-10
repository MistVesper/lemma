import { expect, it } from "vitest";

import { modelBrand } from "./model-brand";

it.each([
    ["anthropic", "claude-opus-5", "claude"],
    ["google", "gemini-3-pro", "gemini"],
    ["glm", "glm-5", "zhipu"],
    ["deepseek", "gpt-oss", "deepseek"],
])("uses the declared vendor %s first", (vendor, id, brand) => {
    expect(modelBrand({ id, vendor })).toBe(brand);
});

it.each([
    ["Claude-Sonnet-5", "claude"],
    ["gemini-2.5-flash", "gemini"],
    ["deepseek-chat", "deepseek"],
    ["zhipu/glm-4.6", "zhipu"],
    ["moonshot-v1-8k", "kimi"],
    ["qwen3-max", "qwen"],
    ["gpt-5.4", "openai"],
    ["o3-mini", "openai"],
])("recognizes the vendor %s names", (id, brand) => {
    expect(modelBrand({ id, vendor: "" })).toBe(brand);
});

it("leaves unknown vendors without a brand", () => {
    expect(modelBrand({ id: "mistral-large", vendor: "mistral" })).toBe(
        undefined,
    );
});
