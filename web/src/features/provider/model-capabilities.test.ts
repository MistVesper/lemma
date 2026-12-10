import { create } from "@bufbuild/protobuf";
import { expect, it } from "vitest";

import { AnthropicFeaturesSchema } from "@/gen/lemma/v1/anthropic_pb";

import { formatContextWindow, modelCapabilities } from "./model-capabilities";

it("lists mounted capabilities once each, in display order", () => {
    const features = {
        case: "anthropic" as const,
        value: create(AnthropicFeaturesSchema, {
            deepseekWebSearch: true,
            thinkingBudgetTokens: { min: 1024, max: 32000 },
            effort: {},
            tools: true,
            imageInput: true,
        }),
    };

    expect(modelCapabilities(features)).toEqual([
        "image",
        "tools",
        "reasoning",
        "web",
    ]);
});

it("lists nothing for a model without mounted capabilities", () => {
    const features = {
        case: "anthropic" as const,
        value: create(AnthropicFeaturesSchema, { stream: {} }),
    };

    expect(modelCapabilities(features)).toEqual([]);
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
