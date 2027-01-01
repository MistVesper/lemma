import { spawn } from "node:child_process";
import path from "node:path";

/**
 * Handles Squirrel.Windows lifecycle flags and returns whether the app should
 * exit.
 */
export function handleSquirrelStartup(
    quit: () => void,
    platform: NodeJS.Platform,
    argv: readonly string[],
    execPath: string,
): boolean {
    if (platform !== "win32") {
        return false;
    }

    const command = argv[1];
    if (command === undefined) {
        return false;
    }
    if (command === "--squirrel-obsolete") {
        quit();
        return true;
    }

    const updateFlag = squirrelUpdateFlag(command);
    if (updateFlag === null) {
        return false;
    }

    const updateExe = path.win32.resolve(
        path.win32.dirname(execPath),
        "..",
        "Update.exe",
    );
    const target = path.win32.basename(execPath);
    let settled = false;
    const finish = (): void => {
        if (settled) {
            return;
        }
        settled = true;
        quit();
    };

    const child = spawn(updateExe, [`${updateFlag}=${target}`], {
        detached: true,
    });
    child.on("close", finish);
    child.on("error", finish);
    return true;
}

const squirrelUpdateFlag = (command: string): string | null => {
    switch (command) {
        case "--squirrel-install":
        case "--squirrel-updated":
            return "--createShortcut";
        case "--squirrel-uninstall":
            return "--removeShortcut";
        default:
            return null;
    }
};
