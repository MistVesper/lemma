import path from "node:path";
import { pathToFileURL } from "node:url";
import type { CustomScheme } from "electron";
import { beforeEach, expect, it, vi } from "vitest";

import { APP_ORIGIN } from "./app-origin";
import {
    isAppUrl,
    registerAppScheme,
    serveApp,
    serveWebFile,
} from "./app-protocol";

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

it("serves app protocol requests through the web file handler", () => {
    serveApp();

    expect(mocks.handle).toHaveBeenCalledWith("app", serveWebFile);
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

    const result = await serveWebFile(
        new Request(`${APP_ORIGIN}/assets/app.js`),
    );

    const target = path.join(__dirname, "../../web-dist/assets/app.js");
    expect(mocks.fetch).toHaveBeenCalledWith(pathToFileURL(target).href);
    expect(result).toBe(response);
});

it("serves index.html for a path without an extension", async () => {
    const response = new Response("app page");
    mocks.fetch.mockResolvedValue(response);

    const result = await serveWebFile(new Request(`${APP_ORIGIN}/sessions/1`));

    const target = path.join(__dirname, "../../web-dist/index.html");
    expect(mocks.fetch).toHaveBeenCalledWith(pathToFileURL(target).href);
    expect(result).toBe(response);
});

it("rejects non-lemma hosts, malformed URLs, bad percent encodings, and directory escapes", async () => {
    const wrongHost = await serveWebFile(
        new Request("app://other/assets/app.js"),
    );
    expect(wrongHost.status).toBe(404);

    const wrongScheme = await serveWebFile(
        new Request("https://lemma/assets/app.js"),
    );
    expect(wrongScheme.status).toBe(404);

    const badRequest = new Request(`${APP_ORIGIN}/`);
    Object.defineProperty(badRequest, "url", { value: ":::invalid" });
    const badUrl = await serveWebFile(badRequest);
    expect(badUrl.status).toBe(404);

    const badPercent = await serveWebFile(
        new Request(`${APP_ORIGIN}/%E0%A4%A`),
    );
    expect(badPercent.status).toBe(400);

    const escaped = await serveWebFile(
        new Request(`${APP_ORIGIN}/%2E%2E%2Foutside.txt`),
    );
    expect(escaped.status).toBe(404);
    expect(mocks.fetch).not.toHaveBeenCalled();
});
