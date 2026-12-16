import { create } from "@bufbuild/protobuf";
import { renderHook } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";

import {
    ApiFormat,
    ModelSchema,
    ProviderSchema,
    ProviderSource,
} from "@/gen/lemma/v1/provider_pb";
import type { Model, Provider } from "@/gen/lemma/v1/provider_pb";
import { READY_STATE } from "@/store/loaded-hook";

import { newModel } from "./new-model";
import { useProviderStore } from "./store";
import { useModelOptions } from "./useModelOptions";

const rpc = vi.hoisted(() => ({
    listProviders:
        vi.fn<
            (
                req: object,
            ) => Promise<{
                providers: [];
                capabilityCatalog: [];
                paramCatalog: [];
                modelTemplates: [];
            }>
        >(),
}));

vi.mock("@/rpc/clients", () => ({ providerClient: rpc }));

const model = (id: string, enabled = true): Model =>
    create(ModelSchema, {
        ...newModel(id, undefined),
        name: `Model ${id}`,
        enabled,
    });

const provider = (
    patch: Omit<Partial<Provider>, "$typeName" | "$unknown"> = {},
): Provider => ({
    ...create(ProviderSchema, {
        id: "custom",
        source: ProviderSource.CUSTOM,
        identifier: "custom",
        name: "Custom",
        enabled: true,
        apiFormat: ApiFormat.OPENAI,
    }),
    ...patch,
});

beforeEach(() => {
    vi.resetAllMocks();
    useProviderStore.setState(useProviderStore.getInitialState());
});

it("offers enabled models of enabled providers and lists every provider with its enabled models", () => {
    useProviderStore.setState({
        loadState: READY_STATE,
        list: [
            provider({
                id: "deepseek-id",
                source: ProviderSource.PREDEFINED,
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
    expect(
        result.current.providers.map((p) => [
            p.id,
            p.enabled,
            p.models.map((m) => m.id),
        ]),
    ).toEqual([
        ["deepseek-id", true, ["deepseek-flash"]],
        ["a", true, ["m1", "m3"]],
        ["b", false, ["m4"]],
        ["c", true, []],
    ]);
    expect(rpc.listProviders).not.toHaveBeenCalled();
});

it("loads the providers on first use", async () => {
    rpc.listProviders.mockResolvedValue({
        providers: [],
        capabilityCatalog: [],
        paramCatalog: [],
        modelTemplates: [],
    });

    renderHook(() => useModelOptions());

    await vi.waitFor(() => {
        expect(useProviderStore.getState().loadState.status).toBe("ready");
    });
    expect(rpc.listProviders).toHaveBeenCalledOnce();
});
