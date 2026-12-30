import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import type { ModelChoice } from "@/gen/surface/ModelChoice";
import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { Provider } from "@/gen/wire/Provider";
import { wireCapabilities, wireModel, wireProvider } from "@/testing/wire";

import { SESSION_REQUEST_CODEC, sessionRequestKey } from "./session-request";
import { useSessionRequest } from "./useSessionRequest";

const M1: ModelChoice = {
    endpointId: "p1:openai-chat-completions",
    model: "m1",
};

const chat = (
    temperature: number,
    apiFormat: ApiFormat = "openai-chat-completions",
): Provider[] => [
    wireProvider({
        id: "p1",
        apiFormat,
        models: [
            wireModel({
                id: "m1",
                capabilities: wireCapabilities({
                    tools: true,
                    deepseek_web_search: true,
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
    }),
];

const targetOf = (
    turnTarget: (() => TurnTarget) | undefined,
): TurnTarget | undefined => {
    let target: TurnTarget | undefined;
    act(() => {
        target = turnTarget?.();
    });
    return target;
};

const storedRequest = () => localStorage.getItem(sessionRequestKey("s1"));

afterEach(() => {
    localStorage.clear();
});

it("targets a turn with the model defaults and pins them for the session", () => {
    const { result, rerender } = renderHook(
        ({ providers }) => useSessionRequest("s1", providers, M1),
        { initialProps: { providers: chat(0.7) } },
    );

    const first = targetOf(result.current.turnTarget);
    expect(first).toEqual({
        choice: M1,
        webSearchMode: "tool",
        params: {
            case: "explicit",
            value: {
                stream: { case: "bool", value: true },
                temperature: { case: "float", value: 0.7 },
            },
        },
    });
    rerender({ providers: chat(1.2) });

    expect(targetOf(result.current.turnTarget)).toEqual(first);
});

it("keeps the web search mode the session chose", () => {
    localStorage.setItem(
        sessionRequestKey("s1"),
        SESSION_REQUEST_CODEC.serialize({ webSearchMode: "off", params: {} }),
    );
    const { result } = renderHook(() => useSessionRequest("s1", chat(0.7), M1));

    expect(targetOf(result.current.turnTarget)?.webSearchMode).toBe("off");
});

it("switches the selected model's parameters and the session's web search mode", () => {
    const { result } = renderHook(() => useSessionRequest("s1", chat(0.7), M1));
    expect(result.current.builtinWebSearch).toBe(true);
    expect(result.current.webSearchMode).toBe("tool");
    expect(
        result.current.params.map(({ name, state }) => [name, state]),
    ).toEqual([
        ["stream", { kind: "bool", on: true, value: true }],
        ["temperature", { kind: "float", on: true, value: 0.7 }],
    ]);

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
    expect(targetOf(result.current.turnTarget)).toEqual({
        choice: M1,
        webSearchMode: "builtin",
        params: {
            case: "explicit",
            value: { stream: { case: "bool", value: true } },
        },
    });
});

it("offers the built-in web search only under an API format that carries it", () => {
    const { result } = renderHook(() =>
        useSessionRequest("s1", chat(0.7, "google-generative-ai"), {
            endpointId: "p1:google-generative-ai",
            model: "m1",
        }),
    );

    act(() => {
        result.current.setWebSearchMode("builtin");
    });

    expect(result.current.builtinWebSearch).toBe(false);
    expect(result.current.webSearchMode).toBe("tool");
});

it.each([
    ["no selected model", null],
    ["a model the providers no longer list", { ...M1, model: "gone" }],
])("offers no turn and stores nothing with %s", (_label, choice) => {
    const { result } = renderHook(() =>
        useSessionRequest("s1", chat(0.7), choice),
    );

    act(() => {
        result.current.setParam("temperature", {
            kind: "float",
            on: false,
            value: 0.7,
        });
    });

    expect(result.current).toMatchObject({
        params: [],
        webSearchMode: "off",
        builtinWebSearch: false,
        turnTarget: undefined,
    });
    expect(storedRequest()).toBeNull();
});

it.each([
    ["stored builtin", "builtin", "off"],
    ["stored tool", "tool", "tool"],
] as const)(
    "resolves webSearchMode without a selected model when %s",
    (_label, storedMode, expected) => {
        localStorage.setItem(
            sessionRequestKey("s1"),
            SESSION_REQUEST_CODEC.serialize({
                webSearchMode: storedMode,
                params: {},
            }),
        );
        const { result } = renderHook(() =>
            useSessionRequest("s1", chat(0.7), null),
        );

        expect(result.current.builtinWebSearch).toBe(false);
        expect(result.current.webSearchMode).toBe(expected);
    },
);
