import { mkdir, readdir, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { test } from "@playwright/test";
import type { Page, TestInfo } from "@playwright/test";

import type { ChatRequest, FakeVendor } from "./fake-vendor.ts";
import type {
    JourneyManifest,
    JourneyStep,
    RequestSummary,
} from "./journey-manifest.ts";

const REPOSITORY = path.join(import.meta.dirname, "..", "..");
const REPORTS = path.join(REPOSITORY, "tmp", "reports", "journeys");
const FEATURE_TAG = /@feature:(\S+)/gu;

export interface JourneyRecorder {
    /**
     * Runs `body` as a Playwright step, then captures `page` and the chat
     * requests the vendor received since the previous step. `key` names the
     * same step in every client.
     */
    step: <T>(
        page: Page,
        key: string,
        label: string,
        body: () => Promise<T>,
    ) => Promise<T>;
    /** Writes the manifest, which only a passed journey has. */
    save: () => Promise<void>;
}

/** Deletes the previous record of this journey and starts a new one. */
export async function startJourneyRecorder(
    { file, title }: TestInfo,
    vendor: FakeVendor,
): Promise<JourneyRecorder> {
    const startedAt = performance.now();
    const client = path.basename(file).startsWith("desktop-")
        ? "desktop"
        : "web";
    const directory = path.join(REPORTS, client);
    const slug = slugOf(title);
    await deleteRecord(directory, slug);

    const steps: JourneyStep[] = [];
    let seenRequests = 0;
    return {
        step: (page, key, label, body) =>
            test.step(label, async () => {
                const result = await body();
                const index = steps.length + 1;
                const screenshotFile = `${slug}-step-${String(index).padStart(2, "0")}.png`;
                await page.screenshot({
                    path: path.join(directory, screenshotFile),
                    type: "png",
                    animations: "disabled",
                });
                const viewport = await page.evaluate(() => ({
                    width: window.innerWidth,
                    height: window.innerHeight,
                }));
                const received = vendor.requests.slice(seenRequests);
                seenRequests += received.length;
                steps.push({
                    index,
                    key,
                    label,
                    screenshotFile,
                    viewport,
                    requestsCaptured: received.map(summaryOf),
                });
                return result;
            }),
        save: async () => {
            const manifest: JourneyManifest = {
                client,
                file: path.relative(REPOSITORY, file).replaceAll("\\", "/"),
                title,
                featureIds: [...title.matchAll(FEATURE_TAG)].flatMap(
                    ([, id]) => id ?? [],
                ),
                durationMs: Math.round(performance.now() - startedAt),
                steps,
            };
            await writeFile(
                path.join(directory, `${slug}.json`),
                `${JSON.stringify(manifest, null, 4)}\n`,
            );
        },
    };
}

/** Creates `directory` and deletes the manifest and frames of `slug` in it. */
async function deleteRecord(directory: string, slug: string): Promise<void> {
    await mkdir(directory, { recursive: true });
    const recorded = (await readdir(directory)).filter(
        (name) => name === `${slug}.json` || name.startsWith(`${slug}-step-`),
    );
    await Promise.all(recorded.map((name) => rm(path.join(directory, name))));
}

function slugOf(title: string): string {
    return title
        .replaceAll(FEATURE_TAG, "")
        .toLowerCase()
        .replaceAll(/[^a-z0-9]+/gu, "-")
        .replaceAll(/^-|-$/gu, "");
}

function summaryOf({ model, stream, messages }: ChatRequest): RequestSummary {
    const content = messages.findLast(({ role }) => role === "user")?.content;
    return {
        model,
        stream,
        lastUserText:
            typeof content === "string" ? content : JSON.stringify(content),
    };
}
