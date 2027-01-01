import { writeFile } from "node:fs/promises";
import path from "node:path";
import { test as base, expect } from "@playwright/test";

import gatedReply from "../replies/gated-reply.json" with { type: "json" };
import plainReply from "../replies/plain-reply.json" with { type: "json" };
import stoppedReply from "../replies/stopped-reply.json" with { type: "json" };
import { startDaemon } from "./daemon-fixture.ts";
import type { Daemon } from "./daemon-fixture.ts";
import { launchDesktop } from "./desktop-fixture.ts";
import type { DesktopClient } from "./desktop-fixture.ts";
import { startFakeVendor } from "./fake-vendor.ts";
import type { FakeVendor } from "./fake-vendor.ts";
import { startJourneyRecorder } from "./journey-recorder.ts";
import type { JourneyRecorder } from "./journey-recorder.ts";
import { startRejectingProxy } from "./rejecting-proxy.ts";
import type { RejectingProxy } from "./rejecting-proxy.ts";
import { blockExternalRequests } from "./renderer-guard.ts";
import {
    createRunDirectory,
    DATA_DIRECTORY,
    keepRunEvidence,
    removeRunDirectory,
} from "./run-directory.ts";

interface Desktop {
    /** Data directory every launch of this journey shares. */
    readonly userData: string;
    launch: () => Promise<DesktopClient>;
}

interface JourneyFixtures {
    runDirectory: string;
    vendor: FakeVendor;
    rejectingProxy: RejectingProxy;
    daemon: Daemon;
    desktop: Desktop;
    recorder: Pick<JourneyRecorder, "step">;
}

/** The host every engine refreshes its model catalog from. */
const EXPECTED_HOST = "models.dev:443";

/**
 * Playwright's `test` with a fresh fake vendor, rejecting proxy, and data
 * directory per journey; a journey fails when its client contacts a host other
 * than loopback and models.dev. `recorder` records the steps of every journey
 * for the atlas `just journeys-atlas` renders.
 */
export const test = base.extend<JourneyFixtures>({
    runDirectory: async ({}, use, testInfo) => {
        const directory = await createRunDirectory();
        await use(directory);
        if (testInfo.status !== testInfo.expectedStatus) {
            await keepRunEvidence(directory, testInfo.outputPath("run"));
        }
        await removeRunDirectory(directory);
    },
    vendor: async ({ runDirectory }, use) => {
        const vendor = await startFakeVendor([
            gatedReply,
            plainReply,
            stoppedReply,
        ]);
        await use(vendor);
        await vendor.close();
        await writeFile(
            path.join(runDirectory, "requests.json"),
            JSON.stringify(vendor.requests, null, 4),
        );
    },
    recorder: [
        async ({ vendor }, use, testInfo) => {
            const recorder = await startJourneyRecorder(testInfo, vendor);
            await use(recorder);
            if (testInfo.status === testInfo.expectedStatus) {
                await recorder.save();
            }
        },
        { auto: true },
    ],
    rejectingProxy: async ({}, use) => {
        const proxy = await startRejectingProxy();
        await use(proxy);
        await proxy.close();
        expect(
            proxy.attemptedHosts.filter((host) => host !== EXPECTED_HOST),
            "external hosts the engine contacted",
        ).toEqual([]);
    },
    context: async ({ context }, use) => {
        const blocked = await blockExternalRequests(context);
        await use(context);
        expect(blocked, "external requests of the page").toEqual([]);
    },
    daemon: async ({ runDirectory, rejectingProxy }, use) => {
        const daemon = await startDaemon(runDirectory, rejectingProxy.url);
        await use(daemon);
        await daemon.stop();
    },
    desktop: async ({ runDirectory, rejectingProxy }, use) => {
        const userData = path.join(runDirectory, DATA_DIRECTORY);
        const clients: DesktopClient[] = [];
        await use({
            userData,
            launch: async () => {
                const client = await launchDesktop(
                    userData,
                    rejectingProxy.url,
                );
                clients.push(client);
                return client;
            },
        });
        await Promise.all(clients.map((client) => client.discard()));
        expect(
            clients.flatMap((client) => client.blockedRequests),
            "external requests of the page",
        ).toEqual([]);
    },
});
