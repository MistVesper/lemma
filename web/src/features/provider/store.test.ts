import { beforeEach, expect, it, vi } from "vitest";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { Provider } from "@/gen/wire/Provider";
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
                capabilityCatalog: CapabilityCatalogItem[];
                paramCatalog: ParamCatalogItem[];
            }>
        >(),
    createProvider: vi.fn<(req: object) => Promise<Provider>>(),
    updateProvider:
        vi.fn<
            (req: {
                id: string;
                apiFormat?: ApiFormat | undefined;
                apiKey?: string | undefined;
                models?: Model[] | undefined;
                enabled?: boolean | undefined;
            }) => Promise<Provider>
        >(),
    resetProvider: vi.fn<(req: { id: string }) => Promise<Provider>>(),
    deleteProvider: vi.fn<(req: { id: string }) => Promise<void>>(),
    fetchModels: vi.fn<(req: { id: string }) => Promise<string[]>>(),
    newModels:
        vi.fn<
            (req: {
                apiFormat: ApiFormat;
                baseUrl: string;
                ids: string[];
            }) => Promise<Model[]>
        >(),
    checkProvider:
        vi.fn<(req: { id: string; model: string }) => Promise<void>>(),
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
        source: "custom",
        enabled: true,
        apiKey,
        identifier: id,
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
        id: "anthropic-id",
        source: "predefined",
        apiKey: "sk-ant",
        enabled: false,
        identifier: "anthropic",
        name: "Anthropic",
        apiFormat: "anthropic-messages",
        baseUrl: "https://api.anthropic.com",
        apiPath: "/v1/messages",
        presetModified: true,
        models: [opusModel],
        ...patch,
    });

const state = () => useProviderStore.getState();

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
    expect(state().loadState).toEqual({ status: "ready" });
    expect(state().capabilityCatalog).toHaveLength(1);
    expect(state().paramCatalog).toHaveLength(1);
    expect(
        state().list.map((provider) => [
            provider.id,
            provider.source,
            provider.apiFormat,
        ]),
    ).toEqual([
        ["a", "custom", "anthropic-messages"],
        ["g", "custom", "google-generative-ai"],
        ["o", "custom", "openai-chat-completions"],
        ["anthropic-id", "predefined", "anthropic-messages"],
    ]);
});

it("captures refresh failures in loadState and recovers on retry", async () => {
    useProviderStore.setState(useProviderStore.getInitialState());
    rpc.listProviders.mockRejectedValueOnce(new Error("boom"));

    await state().refresh();
    expect(state().loadState.status).toBe("error");

    rpc.listProviders.mockResolvedValueOnce({
        providers: [predefinedProvider()],
        capabilityCatalog: [],
        paramCatalog: [],
    });
    await state().refresh();
    expect(state().loadState.status).toBe("ready");
    expect(state().list).toHaveLength(1);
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
        identifier: `n-${apiFormat}`,
        name: "N",
        baseUrl: "https://api.example.com/v1",
        apiKey: "",
        apiPath: "",
        modelsPath: "",
    });

    expect(rpc.createProvider.mock.lastCall?.[0]).toMatchObject({
        apiFormat,
        identifier: `n-${apiFormat}`,
        models: [],
    });
    expect(state().list.at(-1)).toBe(created);
});

it("saves models and connection patches, and resets presets", async () => {
    rpc.updateProvider.mockResolvedValue(predefinedProvider());
    const anthropic = state().list.at(-1)!;

    await state().update("anthropic-id", { models: anthropic.models });
    expect(rpc.updateProvider.mock.lastCall?.[0].models).toEqual([opusModel]);

    rpc.updateProvider.mockResolvedValue(
        predefinedProvider({ enabled: true, apiKey: "sk-new" }),
    );
    await state().update("anthropic-id", { apiKey: "sk-new", enabled: true });
    expect(state().list.at(-1)).toMatchObject({
        enabled: true,
        apiKey: "sk-new",
    });

    rpc.resetProvider.mockResolvedValue(
        predefinedProvider({ presetModified: false }),
    );
    await state().reset("anthropic-id");
    expect(state().list.at(-1)?.presetModified).toBe(false);
});

it("replaces the endpoint and models of a provider that switched its format", async () => {
    const chat = wireProvider({
        id: "o",
        formats: ["openai-chat-completions", "openai-responses"],
        apiKey: "sk-shared",
    });
    const responses: Provider = {
        ...chat,
        apiFormat: "openai-responses",
        apiPath: "/responses",
        models: [opusModel],
    };
    useProviderStore.setState({ list: [chat] });
    rpc.updateProvider.mockResolvedValue(responses);

    await state().update("o", { apiFormat: "openai-responses" });

    expect(rpc.updateProvider).toHaveBeenCalledExactlyOnceWith({
        id: "o",
        apiFormat: "openai-responses",
    });
    expect(state().list).toEqual([responses]);
});

it("removes a deleted custom provider", async () => {
    rpc.deleteProvider.mockResolvedValue();
    await state().remove("g");

    expect(state().list.map((p) => p.id)).toEqual(["a", "o", "anthropic-id"]);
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
