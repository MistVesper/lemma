import type { MessagePortMain } from "electron";

import { isHostCommand } from "./engine-host-protocol";
import type { HostEvent } from "./engine-host-protocol";

interface AddonConnection {
    send(line: string): void;
    close(): void;
}

interface AddonEngine {
    connect(onFrame: (line: string | null) => void): AddonConnection;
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
const openPorts = new Set<MessagePortMain>();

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

const connect = (engine: AddonEngine, port: MessagePortMain): void => {
    let connection: AddonConnection | null = null;
    const disconnect = (): void => {
        if (!openPorts.delete(port)) {
            return;
        }
        connection?.close();
        port.close();
    };
    openPorts.add(port);
    const opened = engine.connect((line) => {
        if (line === null) {
            disconnect();
            return;
        }
        port.postMessage(line);
    });
    if (!openPorts.has(port)) {
        opened.close();
        return;
    }
    connection = opened;
    port.on("message", (event) => {
        const line: unknown = event.data;
        if (typeof line === "string") {
            opened.send(line);
        }
    });
    port.on("close", disconnect);
    port.start();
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
        const opened = state.engine;
        if (command.type === "connect") {
            for (const port of event.ports) {
                if (opened === null) {
                    port.close();
                } else {
                    connect(opened, port);
                }
            }
            return;
        }
        state.stopRequested = true;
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
    post({ type: "ready" });
};

// oxlint-disable-next-line unicorn/prefer-top-level-await -- the engine host is bundled as CommonJS, which has no top-level await
run().catch((err: unknown) => {
    post({
        type: "failed",
        reason: err instanceof Error ? err.message : String(err),
    });
});
