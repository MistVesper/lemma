import { create } from "@bufbuild/protobuf";
import { beforeEach, expect, it, vi } from "vitest";

import {
    SetWebProviderOrderRequest_Function as WebFunction,
    WebProvider_Kind,
    WebProviderSchema,
} from "@/gen/lemma/v1/provider_pb";
import type { WebProvider } from "@/gen/lemma/v1/provider_pb";

import { isWebProviderActive, useWebProviderStore } from "./store";

interface Reply {
    provider?: WebProvider | undefined;
}

const rpc = vi.hoisted(() => ({
    listWebProviders:
        vi.fn<(req: object) => Promise<{ providers: WebProvider[] }>>(),
    updateWebProvider:
        vi.fn<
            (req: {
                id: string;
                apiKey?: string | undefined;
                enabled?: boolean | undefined;
            }) => Promise<Reply>
        >(),
    setWebProviderOrder:
        vi.fn<
            (req: {
                function: WebFunction;
                ids: string[];
            }) => Promise<{ providers: WebProvider[] }>
        >(),
}));

vi.mock("@/rpc/clients", () => ({ providerClient: rpc }));

const provider = (kind: WebProvider_Kind, patch: object = {}) =>
    create(WebProviderSchema, {
        id: `${kind}-id`,
        kind,
        name: WebProvider_Kind[kind],
        enabled: kind === WebProvider_Kind.NATIVE,
        apiKey: kind === WebProvider_Kind.EXA ? "sk-exa" : "",
        searchRank: 1,
        fetchRank: 2,
        ...patch,
    });

const fixtures = () => [
    provider(WebProvider_Kind.NATIVE),
    provider(WebProvider_Kind.EXA),
    provider(WebProvider_Kind.DEEPSEEK),
];

const state = () => useWebProviderStore.getState();

beforeEach(async () => {
    vi.resetAllMocks();
    useWebProviderStore.setState(useWebProviderStore.getInitialState());
    rpc.listWebProviders.mockResolvedValue({ providers: fixtures() });
    await state().refresh();
});

it("loads every web provider directly as protobuf messages without mirror conversion", () => {
    expect(state().loadState).toEqual({ status: "ready" });
    expect(state().list.map((p) => p.kind)).toEqual([
        WebProvider_Kind.NATIVE,
        WebProvider_Kind.EXA,
        WebProvider_Kind.DEEPSEEK,
    ]);
    expect(state().list.map(isWebProviderActive)).toEqual([true, false, false]);
    expect(
        isWebProviderActive(provider(WebProvider_Kind.EXA, { enabled: true })),
    ).toBe(true);
    expect(
        isWebProviderActive(
            provider(WebProvider_Kind.DEEPSEEK, { enabled: true }),
        ),
    ).toBe(false);
});

it("captures listWebProviders errors in loadState and recovers on retry", async () => {
    useWebProviderStore.setState(useWebProviderStore.getInitialState());
    rpc.listWebProviders.mockRejectedValueOnce(new Error("down"));

    await state().refresh();
    expect(state().loadState.status).toBe("error");

    rpc.listWebProviders.mockResolvedValueOnce({ providers: fixtures() });
    await state().refresh();
    expect(state().loadState.status).toBe("ready");
    expect(state().list).toHaveLength(3);
});

it("sends key and enable patches and replaces the updated provider", async () => {
    rpc.updateWebProvider.mockResolvedValue({
        provider: provider(WebProvider_Kind.EXA, {
            enabled: true,
            apiKey: "sk-new",
            name: "Exa",
        }),
    });

    await state().update("2-id", { apiKey: "sk-new", enabled: true });

    expect(rpc.updateWebProvider).toHaveBeenCalledWith({
        id: "2-id",
        apiKey: "sk-new",
        enabled: true,
    });
    expect(state().list[1]).toMatchObject({
        name: "Exa",
        enabled: true,
        apiKey: "sk-new",
    });
});

it("keeps the list when an update returns no provider", async () => {
    const previous = state().list;
    rpc.updateWebProvider.mockResolvedValue({});

    await state().update("2-id", { enabled: false });

    expect(state().list).toBe(previous);
});

it("sets search and fetch orders and stores the returned ranks", async () => {
    rpc.setWebProviderOrder.mockImplementation(({ ids }) =>
        Promise.resolve({
            providers: fixtures().toReversed().slice(0, ids.length),
        }),
    );

    await state().setOrder("search", ["3-id", "2-id"]);
    expect(rpc.setWebProviderOrder.mock.lastCall?.[0]).toEqual({
        function: WebFunction.SEARCH,
        ids: ["3-id", "2-id"],
    });
    expect(state().list.map((item) => item.kind)).toEqual([
        WebProvider_Kind.DEEPSEEK,
        WebProvider_Kind.EXA,
    ]);

    await state().setOrder("fetch", ["2-id", "1-id", "3-id"]);
    expect(rpc.setWebProviderOrder.mock.lastCall?.[0]).toEqual({
        function: WebFunction.FETCH,
        ids: ["2-id", "1-id", "3-id"],
    });
    expect(state().list.map((item) => item.kind)).toEqual([
        WebProvider_Kind.DEEPSEEK,
        WebProvider_Kind.EXA,
        WebProvider_Kind.NATIVE,
    ]);
});
