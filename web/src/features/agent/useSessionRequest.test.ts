import { create } from "@bufbuild/protobuf";
import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import type { ModelProviderGroup } from "@/features/provider";
import {
    ParamValueSchema,
    RequestParamsSchema,
    WebSearchMode,
} from "@/gen/lemma/v1/agent_pb";
import {
    ApiFormat,
    ModelCapabilitiesSchema,
    ModelSchema,
    ParamCatalogItemSchema,
    ParamSpecSchema,
    ParamSurface,
} from "@/gen/lemma/v1/provider_pb";

import { SESSION_REQUEST_CODEC, sessionRequestKey } from "./session-request";
import type { TurnTarget } from "./turn-target";
import type { ModelSelection } from "./useModelSelection";
import { useSessionRequest } from "./useSessionRequest";

const M1: ModelSelection = { providerId: "p1", model: "m1" };

const CATALOG = [
    create(ParamCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        wire: "stream",
        surface: ParamSurface.PARAMS,
        template: create(ParamSpecSchema, {
            key: "stream",
            domain: { case: "flag", value: {} },
        }),
    }),
    create(ParamCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        wire: "temperature",
        surface: ParamSurface.PARAMS,
        step: 0.1,
        template: create(ParamSpecSchema, {
            key: "temperature",
            domain: { case: "floatRange", value: { min: 0, max: 2 } },
        }),
    }),
];

const chat = (
    temperature: number,
    deepseekWebSearch = false,
): ModelProviderGroup[] => [
    {
        id: "p1",
        name: "Acme",
        enabled: true,
        apiFormat: ApiFormat.OPENAI,
        models: [
            create(ModelSchema, {
                id: "m1",
                name: "Model One",
                enabled: true,
                capabilities: create(ModelCapabilitiesSchema, {
                    tools: true,
                    deepseekWebSearch,
                }),
                params: [
                    create(ParamSpecSchema, {
                        key: "stream",
                        domain: { case: "flag", value: { defaultValue: true } },
                    }),
                    create(ParamSpecSchema, {
                        key: "temperature",
                        domain: {
                            case: "floatRange",
                            value: {
                                min: 0,
                                max: 2,
                                defaultValue: temperature,
                            },
                        },
                    }),
                ],
            }),
        ],
    },
];

const targetOf = (
    turnTarget: (selection: ModelSelection) => TurnTarget,
    selection: ModelSelection,
) => {
    let target: TurnTarget | undefined;
    act(() => {
        target = turnTarget(selection);
    });
    return target;
};

afterEach(() => {
    localStorage.clear();
});

it("targets a turn with the model defaults and pins them for the session", () => {
    const { result, rerender } = renderHook(
        ({ groups }) => useSessionRequest("s1", groups, CATALOG, M1),
        { initialProps: { groups: chat(0.7) } },
    );

    const first = targetOf(result.current.turnTarget, M1);
    expect(first).toEqual({
        providerId: "p1",
        model: "m1",
        webSearchMode: WebSearchMode.TOOL,
        params: create(RequestParamsSchema, {
            values: {
                stream: create(ParamValueSchema, {
                    kind: { case: "flag", value: true },
                }),
                temperature: create(ParamValueSchema, {
                    kind: { case: "floatVal", value: 0.7 },
                }),
            },
        }),
    });
    rerender({ groups: chat(1.2) });

    expect(targetOf(result.current.turnTarget, M1)?.params).toEqual(
        first?.params,
    );
});

it("keeps the web search mode the session chose", () => {
    localStorage.setItem(
        sessionRequestKey("s1"),
        SESSION_REQUEST_CODEC.serialize({
            webSearchMode: WebSearchMode.OFF,
            params: {},
        }),
    );
    const { result } = renderHook(() =>
        useSessionRequest("s1", chat(0.7), CATALOG, M1),
    );

    expect(targetOf(result.current.turnTarget, M1)?.webSearchMode).toBe(
        WebSearchMode.OFF,
    );
});

it("sends empty params for a model the providers no longer list", () => {
    const { result } = renderHook(() =>
        useSessionRequest("s1", chat(0.7), CATALOG, M1),
    );

    expect(
        targetOf(result.current.turnTarget, {
            providerId: "p9",
            model: "gone",
        }),
    ).toEqual({
        providerId: "p9",
        model: "gone",
        webSearchMode: WebSearchMode.TOOL,
        params: create(RequestParamsSchema),
    });
    expect(localStorage.getItem(sessionRequestKey("s1"))).toBeNull();
});

it("switches the selected model's parameters and the session's web search mode", () => {
    const { result } = renderHook(() =>
        useSessionRequest("s1", chat(0.7, true), CATALOG, M1),
    );
    expect(result.current.builtinWebSearch).toBe(true);
    expect(result.current.webSearchMode).toBe(WebSearchMode.TOOL);
    expect(
        Object.fromEntries(
            result.current.params.map(({ name, state }) => [name, state]),
        ),
    ).toEqual({
        stream: { kind: "bool", on: true, value: true },
        temperature: { kind: "float", on: true, value: 0.7 },
    });

    act(() => {
        result.current.setParam("temperature", {
            kind: "float",
            on: false,
            value: 0.7,
        });
    });
    act(() => {
        result.current.setWebSearchMode(WebSearchMode.BUILTIN);
    });

    expect(result.current.webSearchMode).toBe(WebSearchMode.BUILTIN);
    expect(targetOf(result.current.turnTarget, M1)).toEqual({
        providerId: "p1",
        model: "m1",
        webSearchMode: WebSearchMode.BUILTIN,
        params: create(RequestParamsSchema, {
            values: {
                stream: create(ParamValueSchema, {
                    kind: { case: "flag", value: true },
                }),
            },
        }),
    });
});

it("offers no parameters and stores nothing without a selected model", () => {
    const { result } = renderHook(() =>
        useSessionRequest("s1", chat(0.7), CATALOG, null),
    );
    expect(result.current.params).toEqual([]);
    expect(result.current.builtinWebSearch).toBe(false);

    act(() => {
        result.current.setParam("temperature", {
            kind: "float",
            on: false,
            value: 0.7,
        });
    });

    expect(localStorage.getItem(sessionRequestKey("s1"))).toBeNull();
});
