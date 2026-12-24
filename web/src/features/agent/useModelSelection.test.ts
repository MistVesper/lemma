import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import type { ModelChoice } from "@/gen/surface/ModelChoice";
import { wireModel, wireProvider } from "@/testing/wire";

import { useModelSelection } from "./useModelSelection";

const M1: ModelChoice = { providerId: "p1", model: "m1" };
const M2: ModelChoice = { providerId: "p2", model: "m2" };
const M3: ModelChoice = { providerId: "p2", model: "m3" };

const PROVIDERS = [
    wireProvider({ id: "p0", models: [wireModel({ enabled: false })] }),
    wireProvider({ id: "p1", models: [wireModel({ id: "m1" })] }),
    wireProvider({
        id: "p2",
        models: [wireModel({ id: "m2" }), wireModel({ id: "m3" })],
    }),
];

const store = (value: unknown) =>
    localStorage.setItem("lemma.model", JSON.stringify(value));

const modelOver = (lastModel: ModelChoice | undefined) =>
    renderHook(() => useModelSelection(PROVIDERS, lastModel)).result.current
        .model;

afterEach(() => {
    localStorage.clear();
});

it("prefers the latest reply model, then the stored one, then the first offered one", () => {
    expect(modelOver(undefined)).toEqual(M1);
    store(M2);
    expect(modelOver(undefined)).toEqual(M2);
    expect(modelOver(M3)).toEqual(M3);
    expect(modelOver({ providerId: "p9", model: "gone" })).toEqual(M2);
});

it("offers no model without providers", () => {
    const { result } = renderHook(() => useModelSelection([], M1));

    expect(result.current.model).toBeNull();
});

it("keeps a picked model over an equal latest reply model until another one replies", () => {
    const { result, rerender } = renderHook(
        ({ lastModel }) => useModelSelection(PROVIDERS, lastModel),
        { initialProps: { lastModel: M1 } },
    );

    act(() => {
        result.current.selectModel(M2);
    });
    expect(result.current.model).toEqual(M2);
    rerender({ lastModel: { ...M1 } });
    expect(result.current.model).toEqual(M2);
    rerender({ lastModel: M3 });
    expect(result.current.model).toEqual(M3);

    expect(modelOver(undefined)).toEqual(M2);
});

it.each([
    ["malformed JSON", "{"],
    ["a non-object", '"p2/m2"'],
    ["an empty model", JSON.stringify({ providerId: "p2", model: "" })],
    ["an empty provider", JSON.stringify({ providerId: "", model: "m2" })],
    ["a missing model", JSON.stringify({ providerId: "p2" })],
    ["a model no longer offered", JSON.stringify({ ...M2, model: "gone" })],
])("ignores a stored choice with %s", (_case, raw) => {
    localStorage.setItem("lemma.model", raw);

    expect(modelOver(undefined)).toEqual(M1);
});
