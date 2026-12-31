import { act, renderHook } from "@testing-library/react";
import { useState } from "react";
import { expect, it } from "vitest";

import type { ModelChoice } from "@/gen/wire/ModelChoice";
import { wireModel, wireProvider } from "@/testing/wire";

import {
    resolveOpenSessionModel,
    useModelSelection,
} from "./useModelSelection";
import type { PickedModel } from "./useModelSelection";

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

const PROVIDERS = [
    wireProvider({ id: "p0", models: [wireModel({ enabled: false })] }),
    wireProvider({ id: "p1", models: [wireModel({ id: "m1" })] }),
    wireProvider({
        id: "p2",
        models: [wireModel({ id: "m2" }), wireModel({ id: "m3" })],
    }),
];

it("prefers the latest reply model, then the engine default, then the first offered one", () => {
    expect(
        resolveOpenSessionModel(PROVIDERS, undefined, null, undefined),
    ).toEqual(M1);
    expect(resolveOpenSessionModel(PROVIDERS, undefined, null, M2)).toEqual(M2);
    expect(resolveOpenSessionModel(PROVIDERS, M3, null, M2)).toEqual(M3);
    expect(
        resolveOpenSessionModel(
            PROVIDERS,
            { endpointId: "p9:openai-chat-completions", model: "gone" },
            null,
            M2,
        ),
    ).toEqual(M2);
    expect(
        resolveOpenSessionModel(PROVIDERS, undefined, null, {
            endpointId: "p9:openai-chat-completions",
            model: "gone",
        }),
    ).toEqual(M1);
});

it("offers no model without providers", () => {
    expect(resolveOpenSessionModel([], M1, null, M2)).toBeNull();
});

it("keeps a picked model over an equal latest reply model until another one replies without writing localStorage", () => {
    const { result, rerender } = renderHook(
        ({ lastModel }) => {
            const [picked, setPicked] = useState<PickedModel | null>(null);
            return useModelSelection(
                PROVIDERS,
                lastModel,
                M3,
                picked,
                setPicked,
            );
        },
        { initialProps: { lastModel: M1 } },
    );

    act(() => {
        result.current.selectModel(M2);
    });
    expect(result.current.model).toEqual(M2);
    expect(localStorage.getItem("lemma.model")).toBeNull();

    rerender({ lastModel: { ...M1 } });
    expect(result.current.model).toEqual(M2);
    rerender({ lastModel: M3 });
    expect(result.current.model).toEqual(M3);
});
