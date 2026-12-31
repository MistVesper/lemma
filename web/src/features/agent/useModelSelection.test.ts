import { act, renderHook } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";

import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { Provider } from "@/gen/wire/Provider";
import { wireModel, wireProvider } from "@/testing/wire";

import { useActiveSessionStore } from "./store";
import { useModelSelection } from "./useModelSelection";

vi.mock("@/rpc/clients", () => ({
    agentClient: {},
    sessionClient: {
        setSessionSettings: vi.fn<() => Promise<void>>().mockResolvedValue(),
    },
}));

const M1: ModelChoice = {
    endpointId: "p1:openai-chat-completions",
    model: "m1",
};
const M2: ModelChoice = {
    endpointId: "p2:openai-chat-completions",
    model: "m2",
};
const M3: ModelChoice = {
    endpointId: "p2:openai-chat-completions",
    model: "m3",
};
const GONE: ModelChoice = {
    endpointId: "p9:openai-chat-completions",
    model: "gone",
};

const PROVIDERS = [
    wireProvider({ id: "p0", models: [wireModel({ enabled: false })] }),
    wireProvider({ id: "p1", models: [wireModel({ id: "m1" })] }),
    wireProvider({
        id: "p2",
        models: [wireModel({ id: "m2" }), wireModel({ id: "m3" })],
    }),
];

const modelOf = (
    providers: Provider[],
    fallback: ModelChoice | undefined,
    defaultModel: ModelChoice | undefined,
) =>
    renderHook(() => useModelSelection("s1", providers, fallback, defaultModel))
        .result.current.model;

beforeEach(() => {
    useActiveSessionStore.setState({ sessionSettings: {} });
});

it("prefers the fallback, then the engine default, then the first offered model", () => {
    expect(modelOf(PROVIDERS, undefined, undefined)).toEqual(M1);
    expect(modelOf(PROVIDERS, undefined, M2)).toEqual(M2);
    expect(modelOf(PROVIDERS, M3, M2)).toEqual(M3);
    expect(modelOf(PROVIDERS, GONE, M2)).toEqual(M2);
    expect(modelOf(PROVIDERS, undefined, GONE)).toEqual(M1);
    expect(modelOf([], M1, M2)).toBeNull();
});

it("stores a selected model for its session alone and keeps it over any fallback", () => {
    const { result, rerender } = renderHook(
        ({ sessionKey, fallback }) =>
            useModelSelection(sessionKey, PROVIDERS, fallback, M3),
        { initialProps: { sessionKey: "s1", fallback: M1 } },
    );

    act(() => {
        result.current.selectModel(M2);
    });
    expect(result.current.model).toEqual(M2);
    expect(useActiveSessionStore.getState().sessionSettings).toEqual({
        s1: { model: M2, params: {} },
    });

    rerender({ sessionKey: "s1", fallback: M3 });
    expect(result.current.model).toEqual(M2);
    rerender({ sessionKey: "s2", fallback: M1 });
    expect(result.current.model).toEqual(M1);
});
