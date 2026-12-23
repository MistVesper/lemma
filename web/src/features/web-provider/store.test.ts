import { beforeEach, expect, it, vi } from "vitest";

import type { WebFunction } from "@/gen/wire/WebFunction";
import type { WebProvider } from "@/gen/wire/WebProvider";
import type { WebProviderKind } from "@/gen/wire/WebProviderKind";
import { wireWebProvider } from "@/testing/wire";

import { isWebProviderActive, useWebProviderStore } from "./store";

const rpc = vi.hoisted(() => ({
    listWebProviders: vi.fn<(req: object) => Promise<WebProvider[]>>(),
    updateWebProvider:
        vi.fn<
            (req: {
                id: string;
                apiKey?: string | undefined;
                enabled?: boolean | undefined;
            }) => Promise<WebProvider>
        >(),
    setWebProviderOrder:
        vi.fn<
            (req: {
                function: WebFunction;
                ids: string[];
            }) => Promise<WebProvider[]>
        >(),
}));

vi.mock("@/rpc/clients", () => ({ providerClient: rpc }));

const provider = (kind: WebProviderKind, patch: object = {}) =>
    wireWebProvider({
        id: `${kind}-id`,
        kind,
        enabled: kind === "native",
        apiKey: kind === "exa" ? "sk-exa" : "",
        searchRank: 1,
        fetchRank: 2,
        ...patch,
    });

const fixtures = () => [
    provider("native"),
    provider("exa"),
    provider("deepSeek"),
];

const state = () => useWebProviderStore.getState();

beforeEach(async () => {
    vi.resetAllMocks();
    useWebProviderStore.setState(useWebProviderStore.getInitialState());
    rpc.listWebProviders.mockResolvedValue(fixtures());
    await state().refresh();
});

it("loads every web provider as the engine sends it", () => {
    expect(state().loadState).toEqual({ status: "ready" });
    expect(state().list.map((p) => p.kind)).toEqual([
        "native",
        "exa",
        "deepSeek",
    ]);
    expect(state().list.map(isWebProviderActive)).toEqual([true, false, false]);
    expect(isWebProviderActive(provider("exa", { enabled: true }))).toBe(true);
    expect(isWebProviderActive(provider("deepSeek", { enabled: true }))).toBe(
        false,
    );
});

it("captures listWebProviders errors in loadState and recovers on retry", async () => {
    useWebProviderStore.setState(useWebProviderStore.getInitialState());
    rpc.listWebProviders.mockRejectedValueOnce(new Error("down"));

    await state().refresh();
    expect(state().loadState.status).toBe("error");

    rpc.listWebProviders.mockResolvedValueOnce(fixtures());
    await state().refresh();
    expect(state().loadState.status).toBe("ready");
    expect(state().list).toHaveLength(3);
});

it("sends key and enable patches and replaces the updated provider", async () => {
    rpc.updateWebProvider.mockResolvedValue(
        provider("exa", { enabled: true, apiKey: "sk-new", name: "Exa" }),
    );

    await state().update("exa-id", { apiKey: "sk-new", enabled: true });

    expect(rpc.updateWebProvider).toHaveBeenCalledWith({
        id: "exa-id",
        apiKey: "sk-new",
        enabled: true,
    });
    expect(state().list[1]).toMatchObject({
        name: "Exa",
        enabled: true,
        apiKey: "sk-new",
    });
});

it("sets search and fetch orders and stores the returned ranks", async () => {
    rpc.setWebProviderOrder.mockImplementation(({ ids }) =>
        Promise.resolve(fixtures().toReversed().slice(0, ids.length)),
    );

    await state().setOrder("search", ["deepSeek-id", "exa-id"]);
    expect(rpc.setWebProviderOrder.mock.lastCall?.[0]).toEqual({
        function: "search",
        ids: ["deepSeek-id", "exa-id"],
    });
    expect(state().list.map((item) => item.kind)).toEqual(["deepSeek", "exa"]);

    await state().setOrder("fetch", ["exa-id", "native-id", "deepSeek-id"]);
    expect(rpc.setWebProviderOrder.mock.lastCall?.[0]).toEqual({
        function: "fetch",
        ids: ["exa-id", "native-id", "deepSeek-id"],
    });
    expect(state().list.map((item) => item.kind)).toEqual([
        "deepSeek",
        "exa",
        "native",
    ]);
});
