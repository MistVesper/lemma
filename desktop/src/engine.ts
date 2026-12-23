import path from "node:path";
import { app, utilityProcess } from "electron";
import type { MessagePortMain, UtilityProcess } from "electron";

import { appendDesktopLog } from "./desktop-log";
import { addonFile } from "./engine-addon";
import { isHostEvent } from "./engine-host-protocol";
import type { HostCommand } from "./engine-host-protocol";

const READY_TIMEOUT_MS = 10_000;
const STOP_GRACE_MS = 5_000;

interface Running {
    proc: UtilityProcess;
    exited: Promise<"exited">;
    ready: boolean;
    stopping: boolean;
}

/** Lifecycle controller for the Electron utility process hosting the engine. */
export interface EngineProcess {
    /** Calls `listener` when a ready engine exits without being stopped. */
    onExit(listener: (detail: string) => void): void;
    /** Starts the engine process, which opens the engine over `userData`. */
    start(): Promise<void>;
    /**
     * Connects the client holding the other end of `port` to a ready engine;
     * closes `port` when none is running.
     */
    connect(port: MessagePortMain): void;
    /**
     * Asks the engine to settle its runs and exit, killing a ready engine that
     * outlives the 5s grace period. An engine that is still opening is awaited
     * until the host closes it once the open completes.
     */
    stop(): Promise<void>;
}

const addonPath = (): string => {
    if (app.isPackaged) {
        return path.join(process.resourcesPath, addonFile());
    }
    const profile = process.env.LEMMA_ENGINE_PROFILE ?? "debug";
    return path.join(__dirname, "../../../target", profile, addonFile());
};

const post = (
    proc: UtilityProcess,
    command: HostCommand,
    ports: MessagePortMain[],
): void => {
    proc.postMessage(command, ports);
};

const isServing = (run: Running): boolean => run.ready && !run.stopping;

/** Creates an isolated engine process controller. */
export function createEngineProcess(): EngineProcess {
    let running: Running | null = null;
    let exitListener: ((detail: string) => void) | null = null;

    return {
        onExit: (listener) => {
            exitListener = listener;
        },
        connect: (port) => {
            if (running === null || !isServing(running)) {
                port.close();
                return;
            }
            post(running.proc, { type: "connect" }, [port]);
        },
        start: async () => {
            if (running !== null) {
                throw new Error("engine already running");
            }
            const proc = utilityProcess.fork(
                path.join(__dirname, "engine-host.cjs"),
                [addonPath(), app.getPath("userData")],
                { serviceName: "Lemma Engine", stdio: "inherit" },
            );
            const exit = Promise.withResolvers<"exited">();
            const run: Running = {
                proc,
                exited: exit.promise,
                ready: false,
                stopping: false,
            };
            running = run;
            const readiness = Promise.withResolvers<"ready">();
            const timer = setTimeout(() => {
                readiness.reject(
                    new Error("engine did not report readiness within 10s"),
                );
                proc.kill();
            }, READY_TIMEOUT_MS);

            proc.on("message", (message: unknown) => {
                if (!isHostEvent(message)) {
                    console.error("engine message rejected:", message);
                    return;
                }
                clearTimeout(timer);
                if (message.type === "ready") {
                    run.ready = true;
                    readiness.resolve("ready");
                } else {
                    readiness.reject(new Error(message.reason));
                    proc.kill();
                }
            });
            proc.on("exit", (code) => {
                clearTimeout(timer);
                running = null;
                exit.resolve("exited");
                readiness.reject(
                    new Error(`engine exited before ready (code ${code})`),
                );
                if (isServing(run)) {
                    appendDesktopLog(
                        `engine exited after ready with code ${code}`,
                    );
                    exitListener?.(`the engine exited with code ${code}`);
                }
            });

            await readiness.promise;
        },
        stop: async () => {
            const current = running;
            if (current === null) {
                return;
            }
            current.stopping = true;
            post(current.proc, { type: "stop" }, []);
            if (!current.ready) {
                await current.exited;
                return;
            }
            const grace = Promise.withResolvers<"timeout">();
            const timer = setTimeout(() => {
                grace.resolve("timeout");
            }, STOP_GRACE_MS);
            const outcome = await Promise.race([current.exited, grace.promise]);
            clearTimeout(timer);
            if (outcome === "timeout") {
                appendDesktopLog(
                    `engine killed after the ${STOP_GRACE_MS}ms stop grace period`,
                );
                current.proc.kill();
            }
        },
    };
}
