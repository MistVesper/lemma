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

    expect(modelCapabilities(model, CATALOG)).toEqual([
        "image",
        "audio",
        "video",
        "file",
        "tools",
        "reasoning",
        "web",
    ]);
});

it("takes reasoning and web parameters from the catalog", () => {
    const byReasoningParam = wireModel({ params: [param("include_thoughts")] });
    const byWebParam = wireModel({ params: [param("web_search_max_uses")] });
    const plain = wireModel({ params: [param("stream")] });

    expect(modelCapabilities(byReasoningParam, CATALOG)).toEqual(["reasoning"]);
    expect(modelCapabilities(byReasoningParam, [])).toEqual([]);
    expect(modelCapabilities(byWebParam, CATALOG)).toEqual(["web"]);
    expect(modelCapabilities(plain, CATALOG)).toEqual([]);
});

it("detects web capability from glm, google, and url flags", () => {
    const byGlm = wireModel({
        capabilities: wireCapabilities({ glm_web_search: true }),
    });
    const byGoogle = wireModel({
        capabilities: wireCapabilities({ google_search: true }),
    });
    const byUrl = wireModel({
        capabilities: wireCapabilities({ url_context: true }),
    });

    expect(modelCapabilities(byGlm, [])).toEqual(["web"]);
    expect(modelCapabilities(byGoogle, [])).toEqual(["web"]);
    expect(modelCapabilities(byUrl, [])).toEqual(["web"]);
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
