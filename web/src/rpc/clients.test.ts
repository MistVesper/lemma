import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { PlatformAdapter } from "@/platform/types";

import { toFailure } from "./errors";

const mocks = vi.hoisted(() => ({
    openChannel: vi.fn<PlatformAdapter["openChannel"]>(),
}));

vi.mock("@/platform/platform", () => ({ getPlatform: () => mocks }));

const sent: unknown[] = [];

const loadClients = () => {
    vi.resetModules();
    return import("./clients");
};

beforeEach(() => {
    sent.length = 0;
    mocks.openChannel.mockResolvedValue({
        send: (line) => {
            sent.push(JSON.parse(line));
        },
    });
});

afterEach(() => {
    vi.restoreAllMocks();
});

it("opens the platform's channel with the first request", async () => {
    const { providerClient } = await loadClients();
    expect(mocks.openChannel).not.toHaveBeenCalled();

    void providerClient.listProviders();

    await vi.waitFor(() => {
        expect(sent).toEqual([{ id: 1, method: "listProviders" }]);
    });
    expect(mocks.openChannel).toHaveBeenCalledOnce();
});

it("gives up on each request that reaches a provider after 15 seconds", async () => {
    const { providerClient } = await loadClients();
    const endpointId = "p1:openai-chat-completions";
    const catalog = {
        apiFormat: "openai-chat-completions",
        baseUrl: "",
        ids: [],
    } as const;

    for (const request of [
        () => providerClient.checkProvider({ endpointId, model: "m1" }),
        () => providerClient.fetchModels({ endpointId }),
        () => providerClient.newModels({ ...catalog, ids: [] }),
    ]) {
        const deadline = new AbortController();
        const timeout = vi
            .spyOn(AbortSignal, "timeout")
            .mockReturnValueOnce(deadline.signal);
        const answered = request().catch(toFailure);

        deadline.abort(new DOMException("late", "TimeoutError"));

        // oxlint-disable-next-line no-await-in-loop -- each request has its own deadline
        expect(await answered).toEqual({ case: "requestTimeout" });
        expect(timeout).toHaveBeenLastCalledWith(15_000);
    }
    await vi.waitFor(() => {
        expect(sent.slice(-2)).toEqual([
            { id: 3, method: "newModels", params: { ...catalog, ids: [] } },
            { id: 3, cancel: true },
        ]);
    });
});
