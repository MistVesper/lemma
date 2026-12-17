import { create } from "@bufbuild/protobuf";
import { describe, expect, it } from "vitest";

import { WebSearchMode } from "@/gen/lemma/v1/agent_pb";
import {
    ApiFormat,
    BoolDomainSchema,
    EnumDomainSchema,
    FloatRangeDomainSchema,
    IntRangeDomainSchema,
    ModelSchema,
    ParamCatalogItemSchema,
    ParamSpecSchema,
    ParamSurface,
    StringListDomainSchema,
} from "@/gen/lemma/v1/provider_pb";

import { buildRequestParams, requestParams } from "./request-params";
import type { ParamState } from "./request-params";

const catalog = [
    create(ParamCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        surface: ParamSurface.PILL,
        wire: "reasoning_effort",
        template: create(ParamSpecSchema, { key: "reasoning_effort" }),
    }),
    create(ParamCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        surface: ParamSurface.WEB,
        wire: "web_search_options.search_context_size",
        template: create(ParamSpecSchema, { key: "web_search_context_size" }),
    }),
    create(ParamCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        surface: ParamSurface.PARAMS,
        wire: "temperature",
        step: 0.1,
        template: create(ParamSpecSchema, { key: "temperature" }),
    }),
    create(ParamCatalogItemSchema, {
        apiFormat: ApiFormat.ANTHROPIC,
        surface: ParamSurface.PARAMS,
        wire: "top_p",
        template: create(ParamSpecSchema, { key: "top_p" }),
    }),
    create(ParamCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        surface: ParamSurface.PARAMS,
        wire: "orphan",
    }),
];

const chatModel = create(ModelSchema, {
    params: [
        create(ParamSpecSchema, {
            key: "reasoning_effort",
            domain: {
                case: "choice",
                value: create(EnumDomainSchema, {
                    values: ["low", "medium", "high"],
                    defaultValue: "medium",
                }),
            },
        }),
        create(ParamSpecSchema, {
            key: "thinking",
            domain: {
                case: "choice",
                value: create(EnumDomainSchema, { values: ["enabled"] }),
            },
        }),
        create(ParamSpecSchema, {
            key: "empty_choice",
            domain: {
                case: "choice",
                value: create(EnumDomainSchema, { values: [] }),
            },
        }),
        create(ParamSpecSchema, {
            key: "effort",
            domain: {
                case: "choice",
                value: create(EnumDomainSchema, { values: [] }),
            },
        }),
        create(ParamSpecSchema, { key: "speed" }),
        create(ParamSpecSchema, {
            key: "web_search_context_size",
            domain: {
                case: "choice",
                value: create(EnumDomainSchema, {
                    values: ["low", "medium"],
                    defaultValue: "medium",
                }),
            },
        }),
        create(ParamSpecSchema, {
            key: "max_completion_tokens",
            domain: {
                case: "intRange",
                value: create(IntRangeDomainSchema, { min: 1n, max: 16_384n }),
            },
        }),
        create(ParamSpecSchema, {
            key: "seed",
            domain: { case: "intRange", value: create(IntRangeDomainSchema) },
        }),
        create(ParamSpecSchema, {
            key: "temperature",
            domain: {
                case: "floatRange",
                value: create(FloatRangeDomainSchema, { min: 0, max: 2 }),
            },
        }),
        create(ParamSpecSchema, {
            key: "top_p",
            domain: {
                case: "floatRange",
                value: create(FloatRangeDomainSchema, { min: 0, max: 1 }),
            },
        }),
        create(ParamSpecSchema, {
            key: "stop",
            domain: {
                case: "stringList",
                value: create(StringListDomainSchema, { maxItems: 0 }),
            },
        }),
        create(ParamSpecSchema, {
            key: "stop_sequences",
            domain: {
                case: "stringList",
                value: create(StringListDomainSchema, { maxItems: 2 }),
            },
        }),
        create(ParamSpecSchema, {
            key: "stream",
            domain: {
                case: "flag",
                value: create(BoolDomainSchema, { defaultValue: true }),
            },
        }),
        create(ParamSpecSchema, {
            key: "store",
            domain: { case: "flag", value: create(BoolDomainSchema) },
        }),
    ],
});

const statesOf = (stored: Record<string, ParamState> = {}) =>
    Object.fromEntries(
        requestParams(chatModel, ApiFormat.OPENAI, catalog, stored).map(
            ({ name, state }) => [name, state],
        ),
    );

describe("requestParams", () => {
    it("initializes mounted parameters from model defaults and skips invalid domains", () => {
        expect(statesOf()).toEqual({
            reasoning_effort: { kind: "choice", on: true, value: "medium" },
            thinking: { kind: "choice", on: false, value: "enabled" },
            web_search_context_size: {
                kind: "choice",
                on: true,
                value: "medium",
            },
            max_completion_tokens: { kind: "int", on: false, value: 1 },
            seed: { kind: "int", on: false, value: 0 },
            temperature: { kind: "float", on: false, value: 0 },
            top_p: { kind: "float", on: false, value: 0 },
            stop: { kind: "list", on: false, value: [] },
            stop_sequences: { kind: "list", on: false, value: [] },
            stream: { kind: "bool", on: true, value: true },
            store: { kind: "bool", on: false, value: true },
        });
    });

    it("clamps and normalizes stored session states against model domains", () => {
        const states = statesOf({
            reasoning_effort: { kind: "choice", on: true, value: "xhigh" },
            thinking: { kind: "choice", on: true, value: "enabled" },
            max_completion_tokens: { kind: "int", on: true, value: 99_999 },
            seed: { kind: "int", on: true, value: -7 },
            temperature: { kind: "float", on: true, value: 5.5 },
            stop: { kind: "list", on: true, value: ["a", "b", "c", "d", "e"] },
            stop_sequences: { kind: "bool", on: true, value: false },
            stream: { kind: "bool", on: false, value: false },
            store: { kind: "int", on: true, value: 3 },
        });

        expect(states).toEqual({
            reasoning_effort: { kind: "choice", on: true, value: "medium" },
            thinking: { kind: "choice", on: true, value: "enabled" },
            web_search_context_size: {
                kind: "choice",
                on: true,
                value: "medium",
            },
            max_completion_tokens: { kind: "int", on: true, value: 16_384 },
            seed: { kind: "int", on: true, value: -7 },
            temperature: { kind: "float", on: true, value: 2 },
            top_p: { kind: "float", on: false, value: 0 },
            stop: { kind: "list", on: true, value: ["a", "b", "c", "d"] },
            stop_sequences: { kind: "list", on: true, value: [] },
            stream: { kind: "bool", on: false, value: false },
            store: { kind: "bool", on: true, value: true },
        });
    });
});

describe("buildRequestParams", () => {
    it("encodes switched-on parameters and gates web-surface parameters on BUILTIN mode", () => {
        const params = requestParams(chatModel, ApiFormat.OPENAI, catalog, {
            max_completion_tokens: { kind: "int", on: true, value: 4096 },
            temperature: { kind: "float", on: true, value: 0.4 },
            stop: { kind: "list", on: true, value: ["END"] },
        });

        const toolMode = buildRequestParams(params, WebSearchMode.TOOL);
        expect(Object.keys(toolMode.values).toSorted()).toEqual([
            "max_completion_tokens",
            "reasoning_effort",
            "stop",
            "stream",
            "temperature",
        ]);
        expect(toolMode.values.reasoning_effort?.kind).toEqual({
            case: "strVal",
            value: "medium",
        });
        expect(toolMode.values.max_completion_tokens?.kind).toEqual({
            case: "intVal",
            value: 4096n,
        });
        expect(toolMode.values.temperature?.kind).toEqual({
            case: "floatVal",
            value: 0.4,
        });
        expect(toolMode.values.stop?.kind).toMatchObject({
            case: "listVal",
            value: { items: ["END"] },
        });
        expect(toolMode.values.stream?.kind).toEqual({
            case: "flag",
            value: true,
        });

        const builtinMode = buildRequestParams(params, WebSearchMode.BUILTIN);
        expect(builtinMode.values.web_search_context_size?.kind).toEqual({
            case: "strVal",
            value: "medium",
        });
    });
});
