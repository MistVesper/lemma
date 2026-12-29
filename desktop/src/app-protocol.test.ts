import path from "node:path";
import { pathToFileURL } from "node:url";
import type { CustomScheme } from "electron";
import { beforeEach, expect, it, vi } from "vitest";

import { APP_ORIGIN } from "./app-origin";
import { isAppUrl, registerAppScheme, serveApp } from "./app-protocol";

const mocks = vi.hoisted(() => ({
    fetch: vi.fn<(url: string) => Promise<Response>>(),
    handle: vi.fn<
        (
            scheme: string,
            handler: (request: Request) => Response | Promise<Response>,
        ) => void
    >(),
    registerSchemesAsPrivileged:
        vi.fn<(customSchemes: CustomScheme[]) => void>(),
}));

vi.mock("electron", () => ({
    net: { fetch: mocks.fetch },
    protocol: {
        handle: mocks.handle,
        registerSchemesAsPrivileged: mocks.registerSchemesAsPrivileged,
    },
}));

beforeEach(() => {
    mocks.fetch.mockReset();
    mocks.handle.mockReset();
    mocks.registerSchemesAsPrivileged.mockReset();
});

it("registers the app scheme as standard, secure, and open to fetch", () => {
    registerAppScheme();

    expect(mocks.registerSchemesAsPrivileged).toHaveBeenCalledWith([
        {
            scheme: "app",
            privileges: { standard: true, secure: true, supportFetchAPI: true },
        },
    ]);
});

const registeredAppHandler = () => {
    serveApp();
    const handler = mocks.handle.mock.lastCall?.[1];
    if (handler === undefined) {
        throw new Error("expected app protocol handler");
    }
    return handler;
};

it("serves app protocol requests through the registered handler", () => {
    serveApp();

    expect(mocks.handle).toHaveBeenCalledWith("app", expect.any(Function));
});

it("recognizes only well-formed URLs on the lemma app origin", () => {
    expect(isAppUrl(`${APP_ORIGIN}/sessions`)).toBe(true);
    expect(isAppUrl("https://lemma/sessions")).toBe(false);
    expect(isAppUrl("app://other/sessions")).toBe(false);
    expect(isAppUrl("not a valid url")).toBe(false);
});

it("serves a file from web-dist", async () => {
    const response = new Response("app code");
    mocks.fetch.mockResolvedValue(response);

    const handle = registeredAppHandler();
    const result = await handle(new Request(`${APP_ORIGIN}/assets/app.js`));

    const target = path.join(__dirname, "../../web-dist/assets/app.js");
    expect(mocks.fetch).toHaveBeenCalledWith(pathToFileURL(target).href);
    expect(result).toBe(response);
});

it("serves index.html for a path without an extension", async () => {
    const response = new Response("app page");
    mocks.fetch.mockResolvedValue(response);

    const handle = registeredAppHandler();
    const result = await handle(new Request(`${APP_ORIGIN}/sessions/1`));

    const target = path.join(__dirname, "../../web-dist/index.html");
    expect(mocks.fetch).toHaveBeenCalledWith(pathToFileURL(target).href);
    expect(result).toBe(response);
});

it("rejects non-lemma hosts, malformed URLs, bad percent encodings, and directory escapes", async () => {
    const handle = registeredAppHandler();

    const wrongHost = await handle(new Request("app://other/assets/app.js"));
    expect(wrongHost.status).toBe(404);

    const wrongScheme = await handle(
        new Request("https://lemma/assets/app.js"),
    );
    expect(wrongScheme.status).toBe(404);

    const badRequest = new Request(`${APP_ORIGIN}/`);
    Object.defineProperty(badRequest, "url", { value: ":::invalid" });
    const badUrl = await handle(badRequest);
    expect(badUrl.status).toBe(404);

    const badPercent = await handle(new Request(`${APP_ORIGIN}/%E0%A4%A`));
    expect(badPercent.status).toBe(400);

    const escaped = await handle(
        new Request(`${APP_ORIGIN}/%2E%2E%2Foutside.txt`),
    );
    expect(escaped.status).toBe(404);
    expect(mocks.fetch).not.toHaveBeenCalled();
});
