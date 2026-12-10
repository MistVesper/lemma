import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { beforeEach, expect, it, vi } from "vitest";

import { AnthropicEffort } from "@/gen/lemma/v1/anthropic_pb";
import {
    ApiFormat,
    ModelSchema,
    ProviderSchema,
    ProviderSource,
} from "@/gen/lemma/v1/provider_pb";
import type { Provider as ProviderProto } from "@/gen/lemma/v1/provider_pb";

import { useProviderStore } from "./store";

interface Reply {
    provider?: ProviderProto | undefined;
}

type ProtoModel = MessageInitShape<typeof ModelSchema>;

const rpc = vi.hoisted(() => ({
    listProviders:
        vi.fn<(req: object) => Promise<{ providers: ProviderProto[] }>>(),
    createProvider:
        vi.fn<
            (req: {
                apiFormat: number;
                identifier: string;
                models?: unknown[];
            }) => Promise<Reply>
        >(),
    updateProvider:
        vi.fn<
            (req: {
                id: string;
                apiKey?: string | undefined;
                models?: { models: ProtoModel[] } | undefined;
                enabled?: boolean | undefined;
            }) => Promise<Reply>
        >(),
    deleteProvider: vi.fn<(req: { id: string }) => Promise<object>>(),
    fetchModels:
        vi.fn<(req: { id: string }) => Promise<{ models: string[] }>>(),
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
    contextWindow: 1000000,
    vendor: "anthropic",
    releaseDate: "2026-09-22",
    features: {
        case: "anthropic",
        value: {
            tools: true,
            imageInput: true,
            maxTokens: { max: 128000, defaultValue: 128000 },
            effort: {
                values: [AnthropicEffort.HIGH, AnthropicEffort.MAX],
                defaultValue: AnthropicEffort.HIGH,
            },
        },
    },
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
            {
                id: "m1",
                name: "m1",
                enabled: true,
                features: { case: "openaiChat", value: { tools: true } },
            },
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
            customProvider("u", ApiFormat.UNSPECIFIED),
            predefinedProvider(),
        ],
    });
    await state().refresh();
});

it("loads custom and predefined providers with endpoints, models, and API formats", () => {
    expect(state().loaded).toBe(true);
    expect(
        state().list.map((provider) => [
            provider.id,
            provider.source,
            provider.apiFormat,
        ]),
    ).toEqual([
        ["a", "custom", "anthropic"],
        ["g", "custom", "gemini"],
        ["o", "custom", "openai"],
        ["u", "custom", "openai"],
        ["anthropic-id", "predefined", "anthropic"],
    ]);
    expect(state().list[0]).toMatchObject({ apiKey: "sk-a", vendor: "" });
    expect(state().list.at(-1)).toMatchObject({
        vendor: "anthropic",
        apiKey: "sk-ant",
        enabled: false,
        baseUrl: "https://api.anthropic.com",
        apiPath: "/v1/messages",
        modelsPath: "",
        presetModified: true,
        models: [
            {
                id: "claude-opus-5-5",
                name: "Claude Opus 5.5",
                enabled: false,
                contextWindow: 1000000,
                vendor: "anthropic",
                releaseDate: "2026-09-22",
            },
        ],
    });
});

it("rejects a listed provider without a source", async () => {
    const previous = state().list;
    rpc.listProviders.mockResolvedValue({
        providers: [create(ProviderSchema, { id: "broken" })],
    });

    await expect(state().refresh()).rejects.toThrow(Error);
    expect(state().list).toBe(previous);
    expect(state().loaded).toBe(true);
});

it("rejects a listed model without features", async () => {
    rpc.listProviders.mockResolvedValue({
        providers: [
            customProvider("bare", ApiFormat.OPENAI, {
                models: [{ id: "m1", name: "m1", enabled: true }],
            }),
        ],
    });

    await expect(state().refresh()).rejects.toThrow(
        "no features in model response",
    );
});

it.each([
    ["openai_responses", ApiFormat.OPENAI_RESPONSES],
    ["anthropic", ApiFormat.ANTHROPIC],
    ["gemini", ApiFormat.GEMINI],
    ["openai", ApiFormat.OPENAI],
] as const)("appends a created %s custom provider", async (fmt, protoFmt) => {
    rpc.createProvider.mockResolvedValue({
        provider: customProvider(`n-${fmt}`, protoFmt),
    });
    const created = await state().create({
        apiFormat: fmt,
        identifier: `n-${fmt}`,
        name: "N",
        baseUrl: "https://api.example.com/v1",
        apiKey: "",
        apiPath: "",
        modelsPath: "",
    });

    expect(rpc.createProvider.mock.lastCall?.[0]).toMatchObject({
        apiFormat: protoFmt,
        identifier: `n-${fmt}`,
    });
    expect(created).toMatchObject({ id: `n-${fmt}`, apiFormat: fmt });
    expect(state().list.at(-1)).toBe(created);
});

it("fails a create the server answers without a provider", async () => {
    rpc.createProvider.mockResolvedValue({});

    await expect(
        state().create({
            apiFormat: "openai",
            identifier: "n",
            name: "N",
            baseUrl: "https://api.example.com",
            apiKey: "",
            apiPath: "",
            modelsPath: "",
        }),
    ).rejects.toThrow("no provider in response");
    expect(state().list).toHaveLength(5);
});

it("saves a model list with every model field and feature unchanged", async () => {
    rpc.updateProvider.mockResolvedValue({ provider: predefinedProvider() });
    const anthropic = state().list.at(-1)!;

    await state().update("anthropic-id", { models: anthropic.models });

    const sent = rpc.updateProvider.mock.lastCall![0].models!.models;
    expect(sent.map((model) => create(ModelSchema, model))).toEqual([
        opusModel,
    ]);
});

it("sends provider patches and replaces the provider", async () => {
    rpc.updateProvider.mockResolvedValue({
        provider: predefinedProvider({ enabled: true, apiKey: "sk-new" }),
    });

    await state().update("anthropic-id", { apiKey: "sk-new", enabled: true });

    expect(rpc.updateProvider.mock.lastCall?.[0]).toEqual({
        id: "anthropic-id",
        name: undefined,
        baseUrl: undefined,
        apiKey: "sk-new",
        enabled: true,
        models: undefined,
        apiPath: undefined,
        modelsPath: undefined,
    });
    expect(state().list.at(-1)).toMatchObject({
        enabled: true,
        apiKey: "sk-new",
    });
});

it("keeps the list when an update returns no provider", async () => {
    rpc.updateProvider.mockResolvedValue({});

    await state().update("o", { name: "Renamed" });

    expect(state().list.find((p) => p.id === "o")?.name).toBe("O");
});

it("removes a deleted custom provider", async () => {
    rpc.deleteProvider.mockResolvedValue({});

    await state().remove("g");

    expect(state().list.map((p) => p.id)).toEqual([
        "a",
        "o",
        "u",
        "anthropic-id",
    ]);
});

it("fetches models and checks a stored provider by id", async () => {
    rpc.fetchModels.mockResolvedValue({ models: ["x", "y"] });
    rpc.checkProvider.mockResolvedValue({ error: "401 Unauthorized" });

    await expect(state().fetchModels("o")).resolves.toEqual(["x", "y"]);
    await expect(state().checkProvider("o", "m1")).resolves.toBe(
        "401 Unauthorized",
    );

    expect(rpc.fetchModels).toHaveBeenCalledWith({ id: "o" });
    expect(rpc.checkProvider).toHaveBeenCalledWith({ id: "o", model: "m1" });
});
