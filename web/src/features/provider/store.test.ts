import { beforeEach, expect, it, vi } from "vitest";

import type { AddProviderEndpointRequest } from "@/gen/wire/AddProviderEndpointRequest";
import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { Model } from "@/gen/wire/Model";
import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { Provider } from "@/gen/wire/Provider";
import type { SetDefaultModelRequest } from "@/gen/wire/SetDefaultModelRequest";
import type { UpdateProviderEndpointRequest } from "@/gen/wire/UpdateProviderEndpointRequest";
import { readyValue } from "@/store/loaded-hook";
import {
    wireCapabilities,
    wireCapabilityItem,
    wireModel,
    wireParamItem,
    wireProvider,
} from "@/testing/wire";

import { useProviderStore } from "./store";

const rpc = vi.hoisted(() => ({
    listProviders:
        vi.fn<
            (
                req: object,
            ) => Promise<{
                providers: Provider[];
                defaultModel?: ModelChoice;
                capabilityCatalog: CapabilityCatalogItem[];
                paramCatalog: ParamCatalogItem[];
            }>
        >(),
    createProvider: vi.fn<(req: object) => Promise<Provider>>(),
    updateProvider:
        vi.fn<(req: { id: string; name: string }) => Promise<Provider>>(),
    updateProviderEndpoint:
        vi.fn<(req: UpdateProviderEndpointRequest) => Promise<Provider>>(),
    addProviderEndpoint:
        vi.fn<(req: AddProviderEndpointRequest) => Promise<Provider>>(),
    removeProviderEndpoint:
        vi.fn<(req: { endpointId: string }) => Promise<Provider>>(),
    resetProvider: vi.fn<(req: { id: string }) => Promise<Provider>>(),
    deleteProvider: vi.fn<(req: { id: string }) => Promise<void>>(),
    fetchModels: vi.fn<(req: { endpointId: string }) => Promise<string[]>>(),
    newModels:
        vi.fn<
            (req: {
                apiFormat: ApiFormat;
                baseUrl: string;
                ids: string[];
            }) => Promise<Model[]>
        >(),
    checkProvider:
        vi.fn<(req: { endpointId: string; model: string }) => Promise<void>>(),
    setDefaultModel: vi.fn<(req: SetDefaultModelRequest) => Promise<void>>(),
}));

vi.mock("@/rpc/clients", () => ({ providerClient: rpc }));

const opusModel = wireModel({
    id: "claude-opus-5-5",
    name: "Claude Opus 5.5",
    enabled: false,
    contextWindow: 1_000_000,
    vendor: "anthropic",
    releaseDate: "2026-09-22",
    capabilities: wireCapabilities({ tools: true, image_input: true }),
    params: [
        {
            key: "max_tokens",
            domain: {
                kind: "int_range",
                min: 1,
                max: 128_000,
                default_value: 128_000,
            },
        },
        {
            key: "effort",
            domain: {
                kind: "enum",
                values: ["high", "max"],
                default_value: "high",
            },
        },
    ],
});

const customProvider = (
    id: string,
    apiFormat: ApiFormat,
    patch: object = {},
    apiKey = "",
) =>
    wireProvider({
        id,
        enabled: true,
        apiKey,
        name: id.toUpperCase(),
        apiFormat,
        baseUrl: "https://api.example.com",
        models: [
            wireModel({
                id: "m1",
                name: "m1",
                enabled: true,
                capabilities: wireCapabilities({ tools: true }),
            }),
        ],
        ...patch,
    });

const predefinedProvider = (patch: object = {}) =>
    wireProvider({
        id: "anthropic",
        builtin: true,
        apiKey: "sk-ant",
        enabled: false,
        name: "Anthropic",
        apiFormat: "anthropic-messages",
        baseUrl: "https://api.anthropic.com",
        apiPath: "/v1/messages",
        resettable: true,
        models: [opusModel],
        ...patch,
    });

const state = () => useProviderStore.getState();
const catalog = () => readyValue(state().data);
const list = () => catalog()?.list ?? [];

beforeEach(async () => {
    vi.resetAllMocks();
    useProviderStore.setState(useProviderStore.getInitialState());
    rpc.listProviders.mockResolvedValue({
        providers: [
            customProvider("a", "anthropic-messages", {}, "sk-a"),
            customProvider("g", "google-generative-ai"),
            customProvider("o", "openai-chat-completions"),
            predefinedProvider(),
        ],
        capabilityCatalog: [wireCapabilityItem({ key: "tools" })],
        paramCatalog: [
            wireParamItem({
                template: { key: "stream", domain: { kind: "bool" } },
            }),
        ],
    });
    await state().refresh();
});

it("loads custom and predefined providers and catalogs as the engine sends them", () => {
    expect(state().data.status).toBe("ready");
    expect(catalog()?.capabilityCatalog).toHaveLength(1);
    expect(catalog()?.paramCatalog).toHaveLength(1);
    expect(
        list().map((provider) => [
            provider.id,
            provider.builtin,
            provider.endpoints.map(({ apiFormat }) => apiFormat),
        ]),
    ).toEqual([
        ["a", false, ["anthropic-messages"]],
        ["g", false, ["google-generative-ai"]],
        ["o", false, ["openai-chat-completions"]],
        ["anthropic", true, ["anthropic-messages"]],
    ]);
});

it("captures refresh failures and recovers on retry", async () => {
    useProviderStore.setState(useProviderStore.getInitialState());
    rpc.listProviders.mockRejectedValueOnce(new Error("boom"));

    await state().refresh();
    expect(state().data.status).toBe("error");

    rpc.listProviders.mockResolvedValueOnce({
        providers: [predefinedProvider()],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    await state().refresh();
    expect(state().data.status).toBe("ready");
    expect(list()).toHaveLength(1);
});

it.each([
    "openai-responses",
    "anthropic-messages",
    "google-generative-ai",
    "openai-chat-completions",
] as const)("appends a created %s custom provider", async (apiFormat) => {
    rpc.createProvider.mockResolvedValue(
        customProvider(`n-${apiFormat}`, apiFormat),
    );
    const created = await state().create({
        apiFormat,
        id: `n-${apiFormat}`,
        name: "N",
        baseUrl: "https://api.example.com/v1",
        apiKey: "",
        apiPath: "",
    });

    expect(rpc.createProvider.mock.lastCall?.[0]).toMatchObject({
        apiFormat,
        id: `n-${apiFormat}`,
        models: [],
    });
    expect(list().at(-1)).toBe(created);
});

it("renames a provider, updates its endpoint, and resets it", async () => {
    const endpointId = "anthropic:anthropic-messages";
    rpc.updateProvider.mockResolvedValue(
        predefinedProvider({ name: "Claude" }),
    );
    await state().rename("anthropic", "Claude");
    expect(rpc.updateProvider).toHaveBeenCalledExactlyOnceWith({
        id: "anthropic",
        name: "Claude",
    });
    expect(list().at(-1)?.name).toBe("Claude");

    const updated = predefinedProvider({ enabled: true, apiKey: "sk-new" });
    rpc.updateProviderEndpoint.mockResolvedValue(updated);
    const patch = { apiKey: "sk-new", enabled: true, models: [opusModel] };
    await state().updateEndpoint(endpointId, patch);
    expect(rpc.updateProviderEndpoint).toHaveBeenCalledExactlyOnceWith({
        endpointId,
        ...patch,
    });
    expect(list().at(-1)).toBe(updated);

    const restored = predefinedProvider({ resettable: false, apiKey: "" });
    rpc.resetProvider.mockResolvedValue(restored);
    await state().reset("anthropic");
    expect(list().at(-1)).toBe(restored);
    expect(list()).toHaveLength(4);
});

it("adds and removes an endpoint of a custom provider", async () => {
    const extended = customProvider("o", "openai-chat-completions", {
        name: "Extended",
    });
    rpc.addProviderEndpoint.mockResolvedValue(extended);
    await expect(
        state().addEndpoint("o", "anthropic-messages", "https://a.dev"),
    ).resolves.toBe(extended);
    expect(rpc.addProviderEndpoint).toHaveBeenCalledExactlyOnceWith({
        providerId: "o",
        apiFormat: "anthropic-messages",
        baseUrl: "https://a.dev",
    });
    expect(list()[2]).toBe(extended);

    const reduced = customProvider("o", "openai-chat-completions");
    rpc.removeProviderEndpoint.mockResolvedValue(reduced);
    await expect(state().removeEndpoint("o:anthropic-messages")).resolves.toBe(
        reduced,
    );
    expect(rpc.removeProviderEndpoint).toHaveBeenCalledExactlyOnceWith({
        endpointId: "o:anthropic-messages",
    });
    expect(list()[2]).toBe(reduced);
});

it("removes a deleted custom provider", async () => {
    rpc.deleteProvider.mockResolvedValue();
    await state().remove("g");

    expect(list().map((p) => p.id)).toEqual(["a", "o", "anthropic"]);
});

it("asks the engine to build the models a provider is about to list", async () => {
    rpc.newModels.mockResolvedValue([opusModel]);

    await expect(
        state().newModels("anthropic-messages", "https://api.example.com", [
            "claude-opus-5-5",
        ]),
    ).resolves.toEqual([opusModel]);
    expect(rpc.newModels.mock.lastCall?.[0]).toEqual({
        apiFormat: "anthropic-messages",
        baseUrl: "https://api.example.com",
        ids: ["claude-opus-5-5"],
    });
});

it("loads, updates, clears, and preserves the default model on failure", async () => {
    const choice: ModelChoice = {
        endpointId: "a:anthropic-messages",
        model: "m1",
    };
    rpc.setDefaultModel.mockResolvedValue();

    expect(catalog()?.defaultModel).toBeUndefined();
    await state().setDefaultModel(choice);
    expect(rpc.setDefaultModel).toHaveBeenLastCalledWith({ model: choice });
    expect(catalog()?.defaultModel).toEqual(choice);

    rpc.setDefaultModel.mockRejectedValueOnce(new Error("rejected"));
    await expect(state().setDefaultModel(null)).rejects.toThrow("rejected");
    expect(catalog()?.defaultModel).toEqual(choice);

    await state().setDefaultModel(null);
    expect(rpc.setDefaultModel).toHaveBeenLastCalledWith({});
    expect(catalog()?.defaultModel).toBeUndefined();

    rpc.listProviders.mockResolvedValueOnce({
        providers: [customProvider("a", "anthropic-messages", {}, "sk-a")],
        defaultModel: choice,
        capabilityCatalog: [],
        paramCatalog: [],
    });
    await state().refresh();
    expect(catalog()?.defaultModel).toEqual(choice);
});
