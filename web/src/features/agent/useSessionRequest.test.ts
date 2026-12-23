import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import type { ModelProviderGroup } from "@/features/provider";
import { wireCapabilities, wireModel, wireParamItem } from "@/testing/wire";

import { SESSION_REQUEST_CODEC, sessionRequestKey } from "./session-request";
import type { TurnTarget } from "./turn-target";
import type { ModelSelection } from "./useModelSelection";
import { useSessionRequest } from "./useSessionRequest";

const M1: ModelSelection = { providerId: "p1", model: "m1" };

const CATALOG = [
    wireParamItem({
        apiFormat: "openai",
        wire: "stream",
        surface: "params",
        template: { key: "stream", domain: { kind: "bool" } },
    }),
    wireParamItem({
        apiFormat: "openai",
        wire: "temperature",
        surface: "params",
        step: 0.1,
        template: {
            key: "temperature",
            domain: { kind: "float_range", min: 0, max: 2 },
        },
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
        apiFormat: "openai",
        models: [
            wireModel({
                id: "m1",
                name: "Model One",
                enabled: true,
                capabilities: wireCapabilities({
                    tools: true,
                    deepseek_web_search: deepseekWebSearch,
                }),
                params: [
                    {
                        key: "stream",
                        domain: { kind: "bool", default_value: true },
                    },
                    {
                        key: "temperature",
                        domain: {
                            kind: "float_range",
                            min: 0,
                            max: 2,
                            default_value: temperature,
                        },
                    },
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
        webSearchMode: "tool",
        params: {
            case: "explicit",
            value: {
                stream: { case: "bool", value: true },
                temperature: { case: "float", value: 0.7 },
            },
        },
    });
    rerender({ groups: chat(1.2) });

    expect(targetOf(result.current.turnTarget, M1)?.params).toEqual(
        first?.params,
    );
});

it("keeps the web search mode the session chose", () => {
    localStorage.setItem(
        sessionRequestKey("s1"),
        SESSION_REQUEST_CODEC.serialize({ webSearchMode: "off", params: {} }),
    );
    const { result } = renderHook(() =>
        useSessionRequest("s1", chat(0.7), CATALOG, M1),
    );

    expect(targetOf(result.current.turnTarget, M1)?.webSearchMode).toBe("off");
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
        webSearchMode: "tool",
        params: { case: "explicit", value: {} },
    });
    expect(localStorage.getItem(sessionRequestKey("s1"))).toBeNull();
});

it("switches the selected model's parameters and the session's web search mode", () => {
    const { result } = renderHook(() =>
        useSessionRequest("s1", chat(0.7, true), CATALOG, M1),
    );
    expect(result.current.builtinWebSearch).toBe(true);
    expect(result.current.webSearchMode).toBe("tool");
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
        result.current.setWebSearchMode("builtin");
    });

    expect(result.current.webSearchMode).toBe("builtin");
    expect(targetOf(result.current.turnTarget, M1)).toEqual({
        providerId: "p1",
        model: "m1",
        webSearchMode: "builtin",
        params: {
            case: "explicit",
            value: { stream: { case: "bool", value: true } },
        },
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
