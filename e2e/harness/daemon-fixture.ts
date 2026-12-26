import { spawn } from "node:child_process";
import { once } from "node:events";
import { createWriteStream } from "node:fs";
import path from "node:path";
import { createInterface } from "node:readline";

import { DAEMON_BINARY } from "./build-outputs.ts";
import { isolatedEnvironment } from "./rejecting-proxy.ts";
import { DATA_DIRECTORY } from "./run-directory.ts";

export interface Daemon {
    /** Origin the daemon serves the web client on. */
    readonly url: string;
    stop: () => Promise<void>;
}

const LISTENING = /^listening on (127\.0\.0\.1:\d+)$/u;

/**
 * Starts `lemma-daemon` on a free port with its working and data directories in
 * `runDirectory`, so it reads no `.env` of the repository, and logs its output
 * to `daemon.log` there.
 */
export async function startDaemon(
    runDirectory: string,
    proxyUrl: string,
): Promise<Daemon> {
    const child = spawn(DAEMON_BINARY, {
        cwd: runDirectory,
        env: {
            ...isolatedEnvironment(proxyUrl),
            LEMMA_DATA_DIR: path.join(runDirectory, DATA_DIRECTORY),
            LEMMA_PORT: "0",
        },
        stdio: ["ignore", "pipe", "pipe"],
        windowsHide: true,
    });
    const exited = once(child, "exit");
    const log = createWriteStream(path.join(runDirectory, "daemon.log"));
    child.stdout.pipe(log, { end: false });
    child.stderr.pipe(log, { end: false });

    const listening = Promise.withResolvers<string>();
    createInterface({ input: child.stdout }).on("line", (line) => {
        const address = LISTENING.exec(line)?.[1];
        if (address !== undefined) {
            listening.resolve(address);
        }
    });
    child.once("error", listening.reject);
    child.once("exit", (code) => {
        listening.reject(
            new Error(`lemma-daemon exited before listening (code ${code})`),
        );
    });

    const address = await listening.promise;
    return {
        url: `http://${address}`,
        stop: async () => {
            child.kill();
            await exited;
            log.end();
            await once(log, "close");
        },
    };
}
