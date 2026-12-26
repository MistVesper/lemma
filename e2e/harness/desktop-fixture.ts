import path from "node:path";
import { _electron } from "@playwright/test";
import type { Page } from "@playwright/test";

import { isolatedEnvironment } from "./rejecting-proxy.ts";
import { blockExternalRequests } from "./renderer-guard.ts";

export interface DesktopClient {
    readonly page: Page;
    /** URLs of the external requests the page tried to send. */
    readonly blockedRequests: readonly string[];
    /** Quits the app as a user does and waits for its process to exit. */
    quit: () => Promise<void>;
    /**
     * Quits a running app without its native dialog about unsaved edits, which
     * would wait for a user.
     */
    discard: () => Promise<void>;
}

const BOOTSTRAP = path.join(import.meta.dirname, "electron-bootstrap.mjs");

/**
 * Launches the unpackaged desktop app over `userData`, which also separates its
 * single-instance lock from the one of an installed app.
 */
export async function launchDesktop(
    userData: string,
    proxyUrl: string,
): Promise<DesktopClient> {
    const app = await _electron.launch({
        args: [
            `--user-data-dir=${userData}`,
            "--lang=en-US",
            `--proxy-server=${proxyUrl}`,
            ...(process.platform === "linux" ? ["--no-sandbox"] : []),
            BOOTSTRAP,
        ],
        env: {
            ...isolatedEnvironment(proxyUrl),
            LEMMA_ENGINE_PROFILE: "debug",
        },
    });
    const blockedRequests = await blockExternalRequests(app.context());
    const page = await app.firstWindow();
    return {
        page,
        blockedRequests,
        quit: () => app.close(),
        discard: async () => {
            await page.close();
            await app.close();
        },
    };
}
