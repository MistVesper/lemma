import { create } from "@bufbuild/protobuf";
import { expect, it } from "vitest";

import {
    ModelCapabilitiesSchema,
    ModelSchema,
    ParamCatalogItemSchema,
    ParamSpecSchema,
    ParamSurface,
} from "@/gen/lemma/v1/provider_pb";

import { formatContextWindow, modelCapabilities } from "./model-capabilities";

const param = (key: string) => create(ParamSpecSchema, { key });

const CATALOG = [
    create(ParamCatalogItemSchema, {
        template: param("include_thoughts"),
        surface: ParamSurface.PARAMS,
        reasoning: true,
    }),
    create(ParamCatalogItemSchema, {
        template: param("web_search_max_uses"),
        surface: ParamSurface.WEB,
    }),
    create(ParamCatalogItemSchema, {
        template: param("stream"),
        surface: ParamSurface.PARAMS,
    }),
];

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
    const byReasoningParam = create(ModelSchema, {
        params: [param("include_thoughts")],
    });
    const byWebParam = create(ModelSchema, {
        params: [param("web_search_max_uses")],
    });
    const plain = create(ModelSchema, { params: [param("stream")] });

    expect(modelCapabilities(byReasoningParam, CATALOG)).toEqual(["reasoning"]);
    expect(modelCapabilities(byReasoningParam, [])).toEqual([]);
    expect(modelCapabilities(byWebParam, CATALOG)).toEqual(["web"]);
    expect(modelCapabilities(plain, CATALOG)).toEqual([]);
});

it("detects web capability from glm, google, and url flags", () => {
    const byGlm = create(ModelSchema, {
        capabilities: create(ModelCapabilitiesSchema, { glmWebSearch: true }),
    });
    const byGoogle = create(ModelSchema, {
        capabilities: create(ModelCapabilitiesSchema, { googleSearch: true }),
    });
    const byUrl = create(ModelSchema, {
        capabilities: create(ModelCapabilitiesSchema, { urlContext: true }),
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
