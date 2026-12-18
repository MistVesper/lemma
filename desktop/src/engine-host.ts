import { isHostCommand } from "./engine-host-protocol";
import type { HostEvent } from "./engine-host-protocol";

interface AddonEngine {
    endpoint(): { port: number; token: string };
    shutdown(): void;
    close(): Promise<void>;
}

interface Addon {
    start(dataDir: string): Promise<AddonEngine>;
}

interface HostState {
    engine: AddonEngine | null;
    stopRequested: boolean;
}

const [addonPath, dataDir] = process.argv.slice(2);
const parent = process.parentPort;

const post = (event: HostEvent): void => {
    // oxlint-disable-next-line unicorn/require-post-message-target-origin -- Electron's parentPort takes no target origin
    parent.postMessage(event);
};

const loadAddon = (file: string): Addon => {
    const module = { exports: {} };
    process.dlopen(module, file);
    // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the addon's exports are declared by lemma-napi, which this build loads
    return module.exports as Addon;
};

const closeEngine = (engine: AddonEngine): void => {
    engine.shutdown();
    void engine
        .close()
        .catch((err: unknown) => {
            console.error("engine close failed:", err);
        })
        .finally(() => process.exit(0));
};

const run = async (): Promise<void> => {
    if (addonPath === undefined || dataDir === undefined) {
        throw new Error(
            "engine host needs the addon path and the data directory",
        );
    }
    const state: HostState = { engine: null, stopRequested: false };
    parent.on("message", (event) => {
        const command: unknown = event.data;
        if (!isHostCommand(command)) {
            console.error("engine host command rejected:", command);
            return;
        }
        state.stopRequested = true;
        const opened = state.engine;
        state.engine = null;
        if (opened !== null) {
            closeEngine(opened);
        }
    });
    const addon = loadAddon(addonPath);
    const opened = await addon.start(dataDir);
    if (state.stopRequested) {
        closeEngine(opened);
        return;
    }
    state.engine = opened;
    const { port, token } = opened.endpoint();
    post({ type: "ready", port, token });
};

// oxlint-disable-next-line unicorn/prefer-top-level-await -- the engine host is bundled as CommonJS, which has no top-level await
run().catch((err: unknown) => {
    post({
        type: "failed",
        reason: err instanceof Error ? err.message : String(err),
    });
});
