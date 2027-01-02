import { expect, it } from "vitest";

import type { ParamSpec } from "@/gen/wire/ParamSpec";
import { wireModel } from "@/testing/wire";

import { formatContextWindow, modelCapabilities } from "./model-capabilities";

const param = (key: string): ParamSpec => ({ key, domain: { kind: "bool" } });

it("lists mounted capabilities once each, in display order", () => {
    const model = wireModel({
        capabilities: [
            "tools",
            "image_input",
            "audio_input",
            "file_input",
            "video_input",
            "deepseek_web_search",
        ],
        params: [param("reasoning_effort"), param("web_search_context_size")],
    });

    expect(modelCapabilities(model, "openai-chat-completions")).toEqual([
        "image",
        "audio",
        "video",
        "file",
        "tools",
        "reasoning",
        "web",
    ]);
});

it("takes reasoning and web search from the parameters of the API format", () => {
    const byReasoningParam = wireModel({ params: [param("include_thoughts")] });
    const byWebParam = wireModel({ params: [param("web_search_max_uses")] });

    expect(modelCapabilities(byReasoningParam, "google-generative-ai")).toEqual(
        ["reasoning"],
    );
    expect(
        modelCapabilities(byReasoningParam, "openai-chat-completions"),
    ).toEqual([]);
    expect(modelCapabilities(byWebParam, "anthropic-messages")).toEqual([
        "web",
    ]);
    expect(modelCapabilities(byWebParam, "openai-chat-completions")).toEqual(
        [],
    );
});

it.each([
    ["openai-chat-completions", "glm_web_search"],
    ["google-generative-ai", "google_search"],
    ["google-generative-ai", "url_context"],
] as const)("shows the web search of %s for %s", (apiFormat, flag) => {
    const model = wireModel({ capabilities: [flag] });

    expect(modelCapabilities(model, apiFormat)).toEqual(["web"]);
    expect(modelCapabilities(model, "openai-responses")).toEqual([]);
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
    [1_024, "1K"],
    [1_000, "1K"],
    [999, "999"],
    [1, "1"],
])("formats %i tokens as %s", (tokens, label) => {
    expect(formatContextWindow(tokens)).toBe(label);
});
