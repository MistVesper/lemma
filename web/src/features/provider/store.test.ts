import { create } from "@bufbuild/protobuf";
import { beforeEach, expect, it, vi } from "vitest";

import {
    ApiFormat,
    ProviderSchema,
    ProviderSource,
} from "@/gen/lemma/v1/provider_pb";
import type { Provider as ProviderProto } from "@/gen/lemma/v1/provider_pb";

import { useProviderStore } from "./store";

interface Reply {
    provider?: ProviderProto | undefined;
}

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
                models?: { models: unknown[] } | undefined;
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
        id: "deepseek-id",
        source: ProviderSource.PREDEFINED,
        apiKey: "sk-deepseek",
        enabled: false,
        identifier: "deepseek-anthropic",
        name: "DeepSeek",
        apiFormat: ApiFormat.ANTHROPIC,
        baseUrl: "https://api.deepseek.com/anthropic",
        models: [
            {
                id: "deepseek-flash",
                name: "deepseek-flash",
                enabled: true,
                features: { case: "anthropic", value: { tools: true } },
            },
            { id: "deepseek-v4-pro", name: "deepseek-v4-pro", enabled: true },
        ],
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

it("loads custom and predefined providers with models and API formats", () => {
    expect(state().loaded).toBe(true);
    expect(
        state().list.map((provider) => [provider.id, provider.source]),
    ).toEqual([
        ["a", "custom"],
        ["g", "custom"],
        ["o", "custom"],
        ["u", "custom"],
        ["deepseek-id", "predefined"],
    ]);
    expect(state().list[0]).toMatchObject({
        apiFormat: "anthropic",
        apiKey: "sk-a",
    });
    expect(state().list[1]).toMatchObject({ apiFormat: "gemini" });
    expect(state().list[2]).toMatchObject({ apiFormat: "openai" });
    expect(state().list[3]).toMatchObject({ apiFormat: "openai" });
    expect(state().list.at(-1)).toMatchObject({
        source: "predefined",
        apiKey: "sk-deepseek",
        apiFormat: "anthropic",
        models: [
            { id: "deepseek-flash", toolCalling: true },
            { id: "deepseek-v4-pro", toolCalling: false },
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
        models: [{ id: "m1", toolCalling: true }],
    });
    expect(created).toMatchObject({ id: `n-${fmt}`, apiFormat: fmt });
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
            models: [],
        }),
    ).rejects.toThrow("no provider in response");
    expect(state().list).toHaveLength(5);
});

it("sends custom patches and replaces the provider", async () => {
    const models = [
        { id: "m1", toolCalling: false },
        { id: "m2", toolCalling: true },
    ];
    rpc.updateProvider.mockResolvedValue({
        provider: customProvider("o", ApiFormat.OPENAI, {
            models: models.map((m) => ({
                id: m.id,
                name: m.id,
                enabled: true,
                features: {
                    case: "openaiChat",
                    value: { tools: m.toolCalling },
                },
            })),
        }),
    });

    await state().updateCustom("o", { models });
    await state().updateCustom("missing-id", { models });
    await state().updateCustom("o", { enabled: false });

    expect(rpc.updateProvider.mock.calls[0]?.[0]).toMatchObject({
        id: "o",
        enabled: undefined,
    });
    expect(rpc.updateProvider.mock.calls[2]?.[0]).toMatchObject({
        models: undefined,
        enabled: false,
    });
    expect(state().list.find((p) => p.id === "o")?.models).toEqual(models);
});

it("sends predefined key and enabled patches", async () => {
    rpc.updateProvider.mockResolvedValue({
        provider: predefinedProvider({ enabled: true }),
    });

    await state().updatePredefined("deepseek-id", { apiKey: "sk-new" });
    await state().updatePredefined("deepseek-id", { enabled: true });

    expect(rpc.updateProvider.mock.calls[0]?.[0]).toMatchObject({
        id: "deepseek-id",
        apiKey: "sk-new",
        enabled: undefined,
    });
    expect(rpc.updateProvider.mock.calls[1]?.[0]).toMatchObject({
        id: "deepseek-id",
        enabled: true,
    });
    expect(state().list.at(-1)).toMatchObject({ enabled: true });
});

it("keeps the list when an update returns no provider", async () => {
    rpc.updateProvider.mockResolvedValue({});

    await state().updateCustom("o", { name: "Renamed" });

    expect(state().list.find((p) => p.id === "o")?.name).toBe("O");
});

it("removes a deleted custom provider", async () => {
    rpc.deleteProvider.mockResolvedValue({});

    await state().remove("g");

    expect(state().list.map((p) => p.id)).toEqual([
        "a",
        "o",
        "u",
        "deepseek-id",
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
