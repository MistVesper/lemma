import { renderHook } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";

import { newModel } from "./new-model";
import { useProviderStore } from "./store";
import type { Model, Provider } from "./store";
import { useModelOptions } from "./useModelOptions";

const rpc = vi.hoisted(() => ({
    listProviders: vi.fn<(req: object) => Promise<{ providers: [] }>>(),
}));

vi.mock("@/rpc/clients", () => ({ providerClient: rpc }));

const model = (id: string, enabled = true): Model => ({
    ...newModel(id, "openai"),
    name: `Model ${id}`,
    enabled,
});

const provider = (patch: Partial<Provider> = {}): Provider => ({
    id: "custom",
    source: "custom",
    vendor: "",
    identifier: "custom",
    name: "Custom",
    enabled: true,
    apiFormat: "openai",
    baseUrl: "",
    apiPath: "",
    modelsPath: "",
    apiKey: "",
    models: [],
    presetModified: false,
    ...patch,
});

beforeEach(() => {
    vi.resetAllMocks();
    useProviderStore.setState(useProviderStore.getInitialState());
});

it("offers enabled models of enabled providers and lists every provider with its enabled models", () => {
    useProviderStore.setState({
        loaded: true,
        list: [
            provider({
                id: "deepseek-id",
                source: "predefined",
                name: "DeepSeek",
                models: [model("deepseek-flash")],
            }),
            provider({
                id: "a",
                name: "Acme",
                models: [model("m1"), model("m2", false), model("m3")],
            }),
            provider({
                id: "b",
                name: "Beta",
                enabled: false,
                models: [model("m4")],
            }),
            provider({ id: "c", name: "Cold" }),
        ],
    });

    const { result } = renderHook(() => useModelOptions());

    expect(result.current.options).toEqual([
        { providerId: "deepseek-id", model: "deepseek-flash" },
        { providerId: "a", model: "m1" },
        { providerId: "a", model: "m3" },
    ]);
    const { features } = newModel("any", "openai");
    expect(result.current.providers).toEqual([
        {
            id: "deepseek-id",
            name: "DeepSeek",
            enabled: true,
            models: [
                {
                    id: "deepseek-flash",
                    name: "Model deepseek-flash",
                    features,
                },
            ],
        },
        {
            id: "a",
            name: "Acme",
            enabled: true,
            models: [
                { id: "m1", name: "Model m1", features },
                { id: "m3", name: "Model m3", features },
            ],
        },
        {
            id: "b",
            name: "Beta",
            enabled: false,
            models: [{ id: "m4", name: "Model m4", features }],
        },
        { id: "c", name: "Cold", enabled: true, models: [] },
    ]);
    expect(rpc.listProviders).not.toHaveBeenCalled();
});

it("loads the providers on first use", async () => {
    rpc.listProviders.mockResolvedValue({ providers: [] });

    renderHook(() => useModelOptions());

    await vi.waitFor(() => {
        expect(useProviderStore.getState().loaded).toBe(true);
    });
    expect(rpc.listProviders).toHaveBeenCalledOnce();
});
