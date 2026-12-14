import { afterEach, expect, it, vi } from "vitest";

const loadClients = () => {
    vi.resetModules();
    return import("./clients");
};

afterEach(() => {
    delete window.lemmaDesktop;
    vi.unstubAllGlobals();
});

it("wires every service client to the browser transport without an Authorization header", async () => {
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
        Promise.resolve(
            new Response(JSON.stringify({ sessions: [] }), {
                status: 200,
                headers: { "content-type": "application/json" },
            }),
        ),
    );
    vi.stubGlobal("fetch", fetch);
    const { agentClient, providerClient, sessionClient } = await loadClients();

    expect(agentClient).toBeDefined();
    expect(providerClient).toBeDefined();
    expect(sessionClient).toBeDefined();
    await expect(sessionClient.listSessions({})).resolves.toMatchObject({
        sessions: [],
    });
    expect(fetch).toHaveBeenCalledOnce();
    const headers = new Headers(fetch.mock.calls[0]?.[1]?.headers);
    expect(headers.get("Authorization")).toBeNull();
});

it("attaches the desktop Bearer token to loopback RPC requests", async () => {
    window.lemmaDesktop = {
        baseUrl: "http://127.0.0.1:54321",
        token: "hex-secret-token",
        titlebarHeight: 40,
        setTitleBar: () => {},
        toggleMaximize: () => {},
        pickDirectory: () => Promise.resolve(null),
    };
    const fetch = vi.fn<typeof globalThis.fetch>(() =>
        Promise.resolve(
            new Response(JSON.stringify({ sessions: [] }), {
                status: 200,
                headers: { "content-type": "application/json" },
            }),
        ),
    );
    vi.stubGlobal("fetch", fetch);
    const { sessionClient } = await loadClients();

    await expect(sessionClient.listSessions({})).resolves.toMatchObject({
        sessions: [],
    });
    expect(fetch).toHaveBeenCalledOnce();
    expect(String(fetch.mock.calls[0]?.[0])).toBe(
        "http://127.0.0.1:54321/lemma.v1.SessionService/ListSessions",
    );
    const headers = new Headers(fetch.mock.calls[0]?.[1]?.headers);
    expect(headers.get("Authorization")).toBe("Bearer hex-secret-token");
});
