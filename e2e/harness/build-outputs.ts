import { existsSync } from "node:fs";
import path from "node:path";

const REPOSITORY = path.join(import.meta.dirname, "..", "..");
const CARGO_OUTPUT = path.join(REPOSITORY, "target", "debug");

export const DESKTOP_DIRECTORY = path.join(REPOSITORY, "desktop");

export const DAEMON_BINARY = path.join(
    CARGO_OUTPUT,
    process.platform === "win32" ? "lemma-daemon.exe" : "lemma-daemon",
);

const REQUIRED_OUTPUTS = [
    {
        file: path.join(REPOSITORY, "web", "dist", "index.html"),
        command: "just web-build",
    },
    { file: DAEMON_BINARY, command: "cargo build -p lemma-daemon" },
    {
        file: path.join(CARGO_OUTPUT, engineAddon()),
        command: "cargo build -p lemma-napi",
    },
    {
        file: path.join(DESKTOP_DIRECTORY, "web-dist", "index.html"),
        command: "just desktop-build",
    },
];

/** Throws an error naming the command for each build output that is missing. */
export function requireBuildOutputs(): void {
    const missing = REQUIRED_OUTPUTS.filter(({ file }) => !existsSync(file));
    if (missing.length > 0) {
        const lines = missing.map(
            ({ file, command }) =>
                `${path.relative(REPOSITORY, file)}: run \`${command}\``,
        );
        throw new Error(`missing build outputs:\n${lines.join("\n")}`);
    }
}

function engineAddon(): string {
    switch (process.platform) {
        case "win32": {
            return "lemma_napi.dll";
        }
        case "darwin": {
            return "liblemma_napi.dylib";
        }
        default: {
            return "liblemma_napi.so";
        }
    }
}
