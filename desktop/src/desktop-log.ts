import fs from "node:fs";
import path from "node:path";
import { app } from "electron";

const RETAINED_LOGS = 7;
const LOG_PREFIX = "desktop.";
const LOG_SUFFIX = ".log";

let retained = false;
let failureReported = false;

/** Directory of the desktop logs, under the user data directory. */
export const logDirectory = (): string =>
    path.join(app.getPath("userData"), "logs");

/**
 * Appends a timestamped line to today's `desktop.<date>.log` under the user
 * data directory, creating the directory and dropping all but the newest 7
 * desktop logs on the first write. A failed write is reported once and never
 * reaches the caller.
 */
export const appendDesktopLog = (message: string): void => {
    try {
        const now = new Date();
        const year = now.getFullYear();
        const month = String(now.getMonth() + 1).padStart(2, "0");
        const day = String(now.getDate()).padStart(2, "0");
        const directory = logDirectory();
        fs.mkdirSync(directory, { recursive: true });
        fs.appendFileSync(
            path.join(
                directory,
                `${LOG_PREFIX}${year}-${month}-${day}${LOG_SUFFIX}`,
            ),
            `${now.toISOString()} ${message}\n`,
        );
        if (!retained) {
            retainNewestLogs(directory);
            retained = true;
        }
    } catch (err) {
        if (failureReported) {
            return;
        }
        failureReported = true;
        console.error("desktop log write failed:", err);
    }
};

const retainNewestLogs = (directory: string): void => {
    const logs = fs
        .readdirSync(directory)
        .filter(
            (name) => name.startsWith(LOG_PREFIX) && name.endsWith(LOG_SUFFIX),
        )
        .toSorted()
        .toReversed();
    for (const name of logs.slice(RETAINED_LOGS)) {
        fs.rmSync(path.join(directory, name));
    }
};
