import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { NewModelsRequest } from "@/gen/wire/NewModelsRequest";
import type { PlatformAdapter } from "@/platform/types";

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

it("forwards provider requests without attaching a client timeout signal", async () => {
    const { providerClient } = await loadClients();
    const timeout = vi.spyOn(AbortSignal, "timeout");
    const endpointId = "p1:openai-chat-completions";
    const catalog: NewModelsRequest = {
        apiFormat: "openai-chat-completions",
        baseUrl: "",
        ids: [],
    };

    void providerClient.checkProvider({ endpointId, model: "m1" });
    void providerClient.fetchModels({ endpointId });
    void providerClient.newModels(catalog);
    void providerClient.setDefaultModel({ model: { endpointId, model: "m1" } });
    void providerClient.setDefaultModel({});

    await vi.waitFor(() => {
        expect(sent).toEqual([
            {
                id: 1,
                method: "checkProvider",
                params: { endpointId, model: "m1" },
            },
            { id: 2, method: "fetchModels", params: { endpointId } },
            { id: 3, method: "newModels", params: catalog },
            {
                id: 4,
                method: "setDefaultModel",
                params: { model: { endpointId, model: "m1" } },
            },
            { id: 5, method: "setDefaultModel", params: {} },
        ]);
    });
    expect(timeout).not.toHaveBeenCalled();
});
