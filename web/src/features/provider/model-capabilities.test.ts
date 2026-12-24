import { expect, it } from "vitest";

import type { ParamSpec } from "@/gen/wire/ParamSpec";
import { wireCapabilities, wireModel, wireParamItem } from "@/testing/wire";

import { formatContextWindow, modelCapabilities } from "./model-capabilities";

const param = (key: string): ParamSpec => ({ key, domain: { kind: "bool" } });

const CATALOG = [
    wireParamItem({
        template: param("include_thoughts"),
        surface: "params",
        reasoning: true,
    }),
    wireParamItem({ template: param("web_search_max_uses"), surface: "web" }),
    wireParamItem({ template: param("stream"), surface: "params" }),
];

it("lists mounted capabilities once each, in display order", () => {
    const model = wireModel({
        capabilities: wireCapabilities({
            image_input: true,
            audio_input: true,
            video_input: true,
            file_input: true,
            tools: true,
            deepseek_web_search: true,
        }),
        params: [param("include_thoughts"), param("web_search_max_uses")],
    });

    expect(
        modelCapabilities(model, "openai-chat-completions", CATALOG),
    ).toEqual(["image", "audio", "video", "file", "tools", "reasoning", "web"]);
});

it("takes reasoning from the catalog and web search from the parameters of the API format", () => {
    const byReasoningParam = wireModel({ params: [param("include_thoughts")] });
    const byWebParam = wireModel({ params: [param("web_search_max_uses")] });

    expect(
        modelCapabilities(byReasoningParam, "openai-chat-completions", CATALOG),
    ).toEqual(["reasoning"]);
    expect(
        modelCapabilities(byReasoningParam, "openai-chat-completions", []),
    ).toEqual([]);
    expect(
        modelCapabilities(byWebParam, "anthropic-messages", CATALOG),
    ).toEqual(["web"]);
    expect(
        modelCapabilities(byWebParam, "openai-chat-completions", CATALOG),
    ).toEqual([]);
});

it.each([
    ["openai-chat-completions", "glm_web_search"],
    ["google-generative-ai", "google_search"],
    ["google-generative-ai", "url_context"],
] as const)("shows the web search of %s for %s", (apiFormat, flag) => {
    const model = wireModel({
        capabilities: wireCapabilities({ [flag]: true }),
    });

    expect(modelCapabilities(model, apiFormat, [])).toEqual(["web"]);
    expect(modelCapabilities(model, "openai-responses", [])).toEqual([]);
});

it.each([
    [128_000, "128K"],
    [131_072, "128K"],
    [200_000, "200K"],
    [1_000_000, "1M"],
    [1_048_576, "1M"],
    [1_500_000, "1.5M"],
    [32_768, "32K"],
    [8_192, "8K"],
])("formats %i tokens as %s", (tokens, label) => {
    expect(formatContextWindow(tokens)).toBe(label);
});
