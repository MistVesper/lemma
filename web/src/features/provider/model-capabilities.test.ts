import { create } from "@bufbuild/protobuf";
import { expect, it } from "vitest";

import {
    BoolDomainSchema,
    IntRangeDomainSchema,
    ModelCapabilitiesSchema,
    ModelSchema,
    ParamSpecSchema,
} from "@/gen/lemma/v1/provider_pb";

import { formatContextWindow, modelCapabilities } from "./model-capabilities";

it("lists mounted capabilities once each, in display order", () => {
    const model = create(ModelSchema, {
        capabilities: create(ModelCapabilitiesSchema, {
            imageInput: true,
            audioInput: true,
            videoInput: true,
            fileInput: true,
            tools: true,
            deepseekWebSearch: true,
        }),
        params: [
            create(ParamSpecSchema, {
                key: "thinking_budget_tokens",
                domain: {
                    case: "intRange",
                    value: create(IntRangeDomainSchema, {
                        min: 1024n,
                        max: 32_000n,
                    }),
                },
            }),
        ],
    });

    expect(modelCapabilities(model)).toEqual([
        "image",
        "audio",
        "video",
        "file",
        "tools",
        "reasoning",
        "web",
    ]);
});

it("detects web capability from web parameter specs and glm/google/url flags", () => {
    const byWebParam = create(ModelSchema, {
        params: [create(ParamSpecSchema, { key: "web_search_max_uses" })],
    });
    const byGlm = create(ModelSchema, {
        capabilities: create(ModelCapabilitiesSchema, { glmWebSearch: true }),
    });
    const byGoogle = create(ModelSchema, {
        capabilities: create(ModelCapabilitiesSchema, { googleSearch: true }),
    });
    const byUrl = create(ModelSchema, {
        capabilities: create(ModelCapabilitiesSchema, { urlContext: true }),
    });
    const none = create(ModelSchema, {
        params: [
            create(ParamSpecSchema, {
                key: "stream",
                domain: { case: "flag", value: create(BoolDomainSchema) },
            }),
        ],
    });

    expect(modelCapabilities(byWebParam)).toEqual(["web"]);
    expect(modelCapabilities(byGlm)).toEqual(["web"]);
    expect(modelCapabilities(byGoogle)).toEqual(["web"]);
    expect(modelCapabilities(byUrl)).toEqual(["web"]);
    expect(modelCapabilities(none)).toEqual([]);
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
