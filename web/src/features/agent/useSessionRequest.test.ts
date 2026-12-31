import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { ModelChoice } from "@/gen/surface/ModelChoice";
import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { Provider } from "@/gen/wire/Provider";
import type { SessionSettings } from "@/gen/wire/SessionSettings";
import { wireCapabilities, wireModel, wireProvider } from "@/testing/wire";

import { EMPTY_SESSION_SETTINGS } from "./session-request";
import { forgetSession, useActiveSessionStore } from "./store";
import { useSessionRequest } from "./useSessionRequest";

const rpc = vi.hoisted(() => ({
    getDraft: vi.fn<(req: { sessionId?: string }) => Promise<string>>(),
    setDraft:
        vi.fn<(req: { sessionId?: string; text: string }) => Promise<void>>(),
    getSessionSettings:
        vi.fn<(req: { sessionId?: string }) => Promise<SessionSettings>>(),
    setSessionSettings:
        vi.fn<
            (req: {
                sessionId?: string;
                settings: SessionSettings;
            }) => Promise<void>
        >(),
}));

vi.mock("@/rpc/clients", () => ({
    agentClient: {
        execute: vi.fn<() => Promise<unknown>>(),
        watchSession: vi.fn<() => AsyncIterable<unknown>>(),
    },
    sessionClient: rpc,
}));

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

beforeEach(() => {
    vi.resetAllMocks();
    rpc.getDraft.mockResolvedValue("");
    rpc.setDraft.mockResolvedValue();
    rpc.getSessionSettings.mockResolvedValue(EMPTY_SESSION_SETTINGS);
    rpc.setSessionSettings.mockResolvedValue();
});

afterEach(() => {
    forgetSession("s1");
    forgetSession("");
    useActiveSessionStore.setState({ sessionSettings: {} });
});

it("targets a turn with the model defaults and pins them through the engine", async () => {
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
    await waitFor(() => {
        expect(rpc.setSessionSettings).toHaveBeenCalled();
    });
});

it("loads and keeps the web search mode stored in the engine", async () => {
    rpc.getSessionSettings.mockResolvedValue({
        webSearchMode: "off",
        params: {},
    });
    const { result } = renderHook(() => useSessionRequest("s1", chat(0.7), M1));

    await waitFor(() => {
        expect(result.current.webSearchMode).toBe("off");
    });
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
    expect(rpc.setSessionSettings).not.toHaveBeenCalled();
});

it.each([
    ["stored builtin", "builtin", "off"],
    ["stored tool", "tool", "tool"],
] as const)(
    "resolves webSearchMode without a selected model when %s",
    async (_label, storedMode, expected) => {
        rpc.getSessionSettings.mockResolvedValue({
            webSearchMode: storedMode,
            params: {},
        });
        const { result } = renderHook(() =>
            useSessionRequest("s1", chat(0.7), null),
        );

        await waitFor(() => {
            expect(result.current.webSearchMode).toBe(expected);
        });
        expect(result.current.builtinWebSearch).toBe(false);
    },
);
