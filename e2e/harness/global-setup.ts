import { builtinModules } from "node:module";
import { build } from "vite";

import { DESKTOP_DIRECTORY, requireBuildOutputs } from "./build-outputs.ts";

const ENTRIES = ["main", "preload", "engine-host"];
const EXTERNAL = [
    "electron",
    ...builtinModules.flatMap((name) => [name, `node:${name}`]),
];

/**
 * Checks the build outputs the journeys run, then bundles the Electron
 * processes of `desktop/src/` to `desktop/.vite/build/` as Electron Forge
 * does.
 */
export default async function globalSetup(): Promise<void> {
    requireBuildOutputs();
    await Promise.all(ENTRIES.map(bundleDesktopEntry));
}

async function bundleDesktopEntry(name: string): Promise<void> {
    await build({
        configFile: false,
        root: DESKTOP_DIRECTORY,
        logLevel: "error",
        build: {
            outDir: ".vite/build",
            emptyOutDir: false,
            copyPublicDir: false,
            lib: {
                entry: `src/${name}.ts`,
                formats: ["cjs"],
                fileName: () => `${name}.cjs`,
            },
            rolldownOptions: { external: EXTERNAL },
        },
        resolve: {
            conditions: ["node"],
            mainFields: ["module", "jsnext:main", "jsnext"],
        },
    });
}
