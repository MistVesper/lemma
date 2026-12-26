import { cp, mkdtemp, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";

/** What a failed journey keeps of its run directory. */
const KEPT_ENTRIES = new Set([
    "daemon.log",
    "drafts.json",
    "logs",
    "requests.json",
    "sessions",
]);

/** Creates an empty directory outside the repository for one journey. */
export function createRunDirectory(): Promise<string> {
    return mkdtemp(path.join(os.tmpdir(), "lemma-e2e-"));
}

/** Copies the logs, session logs, and captured requests of a run to `target`. */
export async function keepRunEvidence(
    runDirectory: string,
    target: string,
): Promise<void> {
    await cp(runDirectory, target, {
        recursive: true,
        filter: (source) => {
            const [root, entry] = path
                .relative(runDirectory, source)
                .split(path.sep);
            return (
                root === "" ||
                (root === DATA_DIRECTORY && entry === undefined) ||
                KEPT_ENTRIES.has(
                    root === DATA_DIRECTORY ? String(entry) : String(root),
                )
            );
        },
    });
}

/** Deletes a run directory once the processes using it have exited. */
export async function removeRunDirectory(runDirectory: string): Promise<void> {
    await rm(runDirectory, {
        recursive: true,
        maxRetries: 10,
        retryDelay: 100,
    });
}

/** Name of the engine's data directory inside a run directory. */
export const DATA_DIRECTORY = "data";
