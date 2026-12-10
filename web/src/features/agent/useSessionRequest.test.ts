import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import type { ModelProviderGroup } from "@/features/provider";
import { RequestOptionsSchema, WebSearchMode } from "@/gen/lemma/v1/agent_pb";
import { OpenaiChatFeaturesSchema } from "@/gen/lemma/v1/openai_chat_pb";

import { SESSION_REQUEST_CODEC, sessionRequestKey } from "./session-request";
import type { TurnTarget } from "./turn-target";
import type { ModelSelection } from "./useModelSelection";
import { useSessionRequest } from "./useSessionRequest";

const M1: ModelSelection = { providerId: "p1", model: "m1" };

const chat = (
    temperature: number,
    deepseekWebSearch = false,
): ModelProviderGroup[] => [
    {
        id: "p1",
        name: "Acme",
        enabled: true,
        models: [
            {
                id: "m1",
                name: "Model One",
                features: {
                    case: "openaiChat",
                    value: create(OpenaiChatFeaturesSchema, {
                        tools: true,
                        deepseekWebSearch,
                        stream: { defaultValue: true },
                        temperature: {
                            min: 0,
                            max: 2,
                            defaultValue: temperature,
                        },
                    } satisfies MessageInitShape<
                        typeof OpenaiChatFeaturesSchema
                    >),
                },
            },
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
        ({ groups }) => useSessionRequest("s1", groups, M1),
        { initialProps: { groups: chat(0.7) } },
    );

    const first = targetOf(result.current.turnTarget, M1);
    expect(first).toEqual({
        providerId: "p1",
        model: "m1",
        webSearchMode: WebSearchMode.TOOL,
        options: create(RequestOptionsSchema, {
            format: {
                case: "openaiChat",
                value: { stream: true, temperature: 0.7 },
            },
        }),
    });
    rerender({ groups: chat(1.2) });

    expect(targetOf(result.current.turnTarget, M1)?.options).toEqual(
        first?.options,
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
    const { result } = renderHook(() => useSessionRequest("s1", chat(0.7), M1));

    expect(targetOf(result.current.turnTarget, M1)?.webSearchMode).toBe(
        WebSearchMode.OFF,
    );
});

it("sends empty options for a model the providers no longer list", () => {
    const { result } = renderHook(() => useSessionRequest("s1", chat(0.7), M1));

    expect(
        targetOf(result.current.turnTarget, {
            providerId: "p9",
            model: "gone",
        }),
    ).toEqual({
        providerId: "p9",
        model: "gone",
        webSearchMode: WebSearchMode.TOOL,
        options: create(RequestOptionsSchema),
    });
    expect(localStorage.getItem(sessionRequestKey("s1"))).toBeNull();
});

it("switches the selected model's parameters and the session's web search mode", () => {
    const { result } = renderHook(() =>
        useSessionRequest("s1", chat(0.7, true), M1),
    );
    expect(result.current.builtinWebSearch).toBe(true);
    expect(result.current.webSearchMode).toBe(WebSearchMode.TOOL);
    expect(
        Object.fromEntries(
            result.current.params.map(({ name, state }) => [name, state]),
        ),
    ).toEqual({
        stream: { kind: "bool", on: true, value: true },
        temperature: { kind: "number", on: true, value: 0.7 },
    });

    act(() => {
        result.current.setParam("temperature", {
            kind: "number",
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
        options: create(RequestOptionsSchema, {
            format: { case: "openaiChat", value: { stream: true } },
        }),
    });
});

it("offers no parameters and stores nothing without a selected model", () => {
    const { result } = renderHook(() =>
        useSessionRequest("s1", chat(0.7), null),
    );
    expect(result.current.params).toEqual([]);
    expect(result.current.builtinWebSearch).toBe(false);

    act(() => {
        result.current.setParam("temperature", {
            kind: "number",
            on: false,
            value: 0.7,
        });
    });

    expect(localStorage.getItem(sessionRequestKey("s1"))).toBeNull();
});
