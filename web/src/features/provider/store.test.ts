import { create } from "@bufbuild/protobuf";
import { beforeEach, expect, it, vi } from "vitest";

import {
    ApiFormat,
    CapabilityCatalogItemSchema,
    EnumDomainSchema,
    IntRangeDomainSchema,
    ModelCapabilitiesSchema,
    ModelSchema,
    ParamCatalogItemSchema,
    ParamSpecSchema,
    ProviderSchema,
    ProviderSource,
} from "@/gen/lemma/v1/provider_pb";
import type {
    CapabilityCatalogItem,
    Model,
    ParamCatalogItem,
    Provider,
} from "@/gen/lemma/v1/provider_pb";

import { useProviderStore } from "./store";

interface Reply {
    provider?: Provider | undefined;
}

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
    createProvider: vi.fn<(req: object) => Promise<Reply>>(),
    updateProvider:
        vi.fn<
            (req: {
                id: string;
                apiKey?: string | undefined;
                models?: { models: Model[] } | undefined;
                enabled?: boolean | undefined;
            }) => Promise<Reply>
        >(),
    resetProvider: vi.fn<(req: { id: string }) => Promise<Reply>>(),
    deleteProvider: vi.fn<(req: { id: string }) => Promise<object>>(),
    fetchModels:
        vi.fn<(req: { id: string }) => Promise<{ models: string[] }>>(),
    newModels:
        vi.fn<
            (req: {
                apiFormat: ApiFormat;
                baseUrl: string;
                ids: string[];
            }) => Promise<{ models: Model[] }>
        >(),
    checkProvider:
        vi.fn<
            (req: { id: string; model: string }) => Promise<{ error: string }>
        >(),
}));

vi.mock("@/rpc/clients", () => ({ providerClient: rpc }));

const opusModel = create(ModelSchema, {
    id: "claude-opus-5-5",
    name: "Claude Opus 5.5",
    enabled: false,
    contextWindow: 1_000_000,
    vendor: "anthropic",
    releaseDate: "2026-09-22",
    capabilities: create(ModelCapabilitiesSchema, {
        tools: true,
        imageInput: true,
    }),
    params: [
        create(ParamSpecSchema, {
            key: "max_tokens",
            domain: {
                case: "intRange",
                value: create(IntRangeDomainSchema, {
                    min: 1n,
                    max: 128_000n,
                    defaultValue: 128_000n,
                }),
            },
        }),
        create(ParamSpecSchema, {
            key: "effort",
            domain: {
                case: "choice",
                value: create(EnumDomainSchema, {
                    values: ["high", "max"],
                    defaultValue: "high",
                }),
            },
        }),
    ],
});

const customProvider = (
    id: string,
    apiFormat: ApiFormat,
    patch: object = {},
    apiKey = "",
) =>
    create(ProviderSchema, {
        id,
        source: ProviderSource.CUSTOM,
        enabled: true,
        apiKey,
        identifier: id,
        name: id.toUpperCase(),
        apiFormat,
        baseUrl: "https://api.example.com",
        models: [
            create(ModelSchema, {
                id: "m1",
                name: "m1",
                enabled: true,
                capabilities: create(ModelCapabilitiesSchema, { tools: true }),
            }),
        ],
        ...patch,
    });

const predefinedProvider = (patch: object = {}) =>
    create(ProviderSchema, {
        id: "anthropic-id",
        source: ProviderSource.PREDEFINED,
        vendor: "anthropic",
        apiKey: "sk-ant",
        enabled: false,
        identifier: "anthropic",
        name: "Anthropic",
        apiFormat: ApiFormat.ANTHROPIC,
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
            customProvider("a", ApiFormat.ANTHROPIC, {}, "sk-a"),
            customProvider("g", ApiFormat.GEMINI),
            customProvider("o", ApiFormat.OPENAI),
            predefinedProvider(),
        ],
        capabilityCatalog: [
            create(CapabilityCatalogItemSchema, { key: "tools" }),
        ],
        paramCatalog: [create(ParamCatalogItemSchema, { wire: "stream" })],
    });
    await state().refresh();
});

it("loads custom and predefined providers and catalogs directly as protobuf messages", () => {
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
        ["a", ProviderSource.CUSTOM, ApiFormat.ANTHROPIC],
        ["g", ProviderSource.CUSTOM, ApiFormat.GEMINI],
        ["o", ProviderSource.CUSTOM, ApiFormat.OPENAI],
        ["anthropic-id", ProviderSource.PREDEFINED, ApiFormat.ANTHROPIC],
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
    ApiFormat.OPENAI_RESPONSES,
    ApiFormat.ANTHROPIC,
    ApiFormat.GEMINI,
    ApiFormat.OPENAI,
])("appends a created %s custom provider", async (apiFormat) => {
    rpc.createProvider.mockResolvedValue({
        provider: customProvider(`n-${apiFormat}`, apiFormat),
    });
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
    });
    expect(state().list.at(-1)).toBe(created);
});

it("fails a create the server answers without a provider", async () => {
    rpc.createProvider.mockResolvedValue({});

    await expect(
        state().create({
            apiFormat: ApiFormat.OPENAI,
            identifier: "n",
            name: "N",
            baseUrl: "https://api.example.com",
            apiKey: "",
            apiPath: "",
            modelsPath: "",
        }),
    ).rejects.toThrow("no provider in response");
});

it("saves models and connection patches, resets presets, and handles empty replies", async () => {
    rpc.updateProvider.mockResolvedValue({ provider: predefinedProvider() });
    const anthropic = state().list.at(-1)!;

    await state().update("anthropic-id", { models: anthropic.models });
    expect(rpc.updateProvider.mock.lastCall?.[0].models?.models).toEqual([
        opusModel,
    ]);

    rpc.updateProvider.mockResolvedValue({
        provider: predefinedProvider({ enabled: true, apiKey: "sk-new" }),
    });
    await state().update("anthropic-id", { apiKey: "sk-new", enabled: true });
    expect(state().list.at(-1)).toMatchObject({
        enabled: true,
        apiKey: "sk-new",
    });

    rpc.updateProvider.mockResolvedValue({});
    await state().update("o", { name: "Renamed" });
    expect(state().list.find((p) => p.id === "o")?.name).toBe("O");

    rpc.resetProvider.mockResolvedValue({
        provider: predefinedProvider({ presetModified: false }),
    });
    await state().reset("anthropic-id");
    expect(state().list.at(-1)?.presetModified).toBe(false);
});

it("removes a deleted custom provider and proxies fetchModels and checkProvider", async () => {
    rpc.deleteProvider.mockResolvedValue({});
    await state().remove("g");
    expect(state().list.map((p) => p.id)).toEqual(["a", "o", "anthropic-id"]);

    rpc.fetchModels.mockResolvedValue({ models: ["x", "y"] });
    rpc.checkProvider.mockResolvedValue({ error: "401 Unauthorized" });

    await expect(state().fetchModels("o")).resolves.toEqual(["x", "y"]);
    await expect(state().checkProvider("o", "m1")).resolves.toBe(
        "401 Unauthorized",
    );
});

it("asks the engine to build the models a provider is about to list", async () => {
    rpc.newModels.mockResolvedValue({ models: [opusModel] });

    await expect(
        state().newModels(ApiFormat.ANTHROPIC, "https://api.example.com", [
            "claude-opus-5-5",
        ]),
    ).resolves.toEqual([opusModel]);
    expect(rpc.newModels.mock.lastCall?.[0]).toEqual({
        apiFormat: ApiFormat.ANTHROPIC,
        baseUrl: "https://api.example.com",
        ids: ["claude-opus-5-5"],
    });
});
