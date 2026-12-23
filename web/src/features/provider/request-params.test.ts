import { describe, expect, it } from "vitest";

import type { WebSearchMode } from "@/gen/wire/WebSearchMode";
import { wireModel, wireParamItem } from "@/testing/wire";

import { buildRequestParams, requestParams } from "./request-params";
import type { ParamState, RequestParam } from "./request-params";

const catalog = [
    wireParamItem({
        apiFormat: "openai",
        surface: "pill",
        wire: "reasoning_effort",
        template: { key: "reasoning_effort", domain: { kind: "bool" } },
    }),
    wireParamItem({
        apiFormat: "openai",
        surface: "web",
        wire: "web_search_options.search_context_size",
        template: { key: "web_search_context_size", domain: { kind: "bool" } },
    }),
    wireParamItem({
        apiFormat: "openai",
        surface: "params",
        wire: "temperature",
        step: 0.1,
        template: { key: "temperature", domain: { kind: "bool" } },
    }),
    wireParamItem({
        apiFormat: "anthropic",
        surface: "params",
        wire: "top_p",
        template: { key: "top_p", domain: { kind: "bool" } },
    }),
];

const chatModel = wireModel({
    params: [
        {
            key: "reasoning_effort",
            domain: {
                kind: "enum",
                values: ["low", "medium", "high"],
                default_value: "medium",
            },
        },
        { key: "thinking", domain: { kind: "enum", values: ["enabled"] } },
        { key: "empty_choice", domain: { kind: "enum", values: [] } },
        { key: "effort", domain: { kind: "enum", values: [] } },
        {
            key: "web_search_context_size",
            domain: {
                kind: "enum",
                values: ["low", "medium"],
                default_value: "medium",
            },
        },
        {
            key: "max_completion_tokens",
            domain: { kind: "int_range", min: 1, max: 16_384 },
        },
        { key: "seed", domain: { kind: "int_range" } },
        { key: "temperature", domain: { kind: "float_range", min: 0, max: 2 } },
        { key: "top_p", domain: { kind: "float_range", min: 0, max: 1 } },
        { key: "stop", domain: { kind: "string_list", max_items: 4 } },
        {
            key: "stop_sequences",
            domain: { kind: "string_list", max_items: 2 },
        },
        { key: "stream", domain: { kind: "bool", default_value: true } },
        { key: "store", domain: { kind: "bool" } },
    ],
});

const statesOf = (stored: Record<string, ParamState> = {}) =>
    Object.fromEntries(
        requestParams(chatModel, "openai", catalog, stored).map(
            ({ name, state }) => [name, state],
        ),
    );

describe("requestParams", () => {
    it("initializes mounted parameters from model defaults and skips a choice without values", () => {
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

const valuesOf = (params: RequestParam[], webSearchMode: WebSearchMode) => {
    const sent = buildRequestParams(params, webSearchMode);
    return sent.case === "explicit" ? sent.value : {};
};

describe("buildRequestParams", () => {
    it("encodes switched-on parameters and gates web-surface parameters on built-in mode", () => {
        const params = requestParams(chatModel, "openai", catalog, {
            max_completion_tokens: { kind: "int", on: true, value: 4096 },
            temperature: { kind: "float", on: true, value: 0.4 },
            stop: { kind: "list", on: true, value: ["END"] },
        });

        const toolMode = valuesOf(params, "tool");
        expect(Object.keys(toolMode).toSorted()).toEqual([
            "max_completion_tokens",
            "reasoning_effort",
            "stop",
            "stream",
            "temperature",
        ]);
        expect(toolMode.reasoning_effort).toEqual({
            case: "str",
            value: "medium",
        });
        expect(toolMode.max_completion_tokens).toEqual({
            case: "int",
            value: 4096,
        });
        expect(toolMode.temperature).toEqual({ case: "float", value: 0.4 });
        expect(toolMode.stop).toEqual({ case: "strings", value: ["END"] });
        expect(toolMode.stream).toEqual({ case: "bool", value: true });

        const builtinMode = valuesOf(params, "builtin");
        expect(builtinMode.web_search_context_size).toEqual({
            case: "str",
            value: "medium",
        });
    });
});
