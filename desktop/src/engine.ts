import path from "node:path";
import { app, utilityProcess } from "electron";
import type { MessagePortMain, UtilityProcess } from "electron";

import { appendDesktopLog } from "./desktop-log";
import { addonFile } from "./engine-addon";
import type { HostCommand, HostEvent } from "./engine-host-protocol";

const READY_TIMEOUT_MS = 10_000;
const STOP_GRACE_MS = 5_000;

type Timer = ReturnType<typeof setTimeout>;

interface Host {
    proc: UtilityProcess;
    exited: Promise<undefined>;
}

/**
 * The engine process from its fork to its exit. The `deadline` of `starting`
 * ends the open; `stopping` keeps it until the host reports readiness, which
 * starts the grace period, and has none once the process is killed.
 */
type EngineState =
    | { case: "stopped" }
    | ({
          case: "starting";
          opened: PromiseWithResolvers<undefined>;
          deadline: Timer;
      } & Host)
    | ({ case: "serving" } & Host)
    | ({ case: "stopping"; deadline: Timer | undefined } & Host);

type StartingEngine = Extract<EngineState, { case: "starting" }>;

/** Lifecycle controller for the Electron utility process hosting the engine. */
interface EngineProcess {
    /** Calls `listener` when a ready engine exits without being stopped. */
    onExit(listener: (detail: string) => void): void;
    /**
     * Starts the engine process, which opens the engine over `userData`;
     * rejects when it is stopped before it is ready.
     */
    start(): Promise<void>;
    /**
     * Connects the client holding the other end of `port` to a ready engine;
     * closes `port` when none is running.
     */
    connect(port: MessagePortMain): void;
    /**
     * Asks the engine to settle its runs and exit, and resolves once the
     * process has exited. A ready engine is killed after a 5s grace period, and
     * one that is still opening when its 10s to open are over.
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

const killAfterGrace = (proc: UtilityProcess): Timer =>
    setTimeout(() => {
        appendDesktopLog(
            `engine killed after the ${STOP_GRACE_MS}ms stop grace period`,
        );
        proc.kill();
    }, STOP_GRACE_MS);

/** Creates an isolated engine process controller. */
export function createEngineProcess(): EngineProcess {
    let state: EngineState = { case: "stopped" };
    let exitListener: ((detail: string) => void) | null = null;

    const abandonOpen = (
        { proc, exited, opened, deadline }: StartingEngine,
        reason: string,
    ): void => {
        clearTimeout(deadline);
        state = { case: "stopping", proc, exited, deadline: undefined };
        opened.reject(new Error(reason));
        proc.kill();
    };

    const expireOpen = (): void => {
        switch (state.case) {
            case "starting":
                abandonOpen(
                    state,
                    "engine did not report readiness within 10s",
                );
                break;
            case "stopping":
                appendDesktopLog(
                    `engine killed while it opened for ${READY_TIMEOUT_MS}ms`,
                );
                state.proc.kill();
                break;
            case "stopped":
            case "serving":
                break;
        }
    };

    const handleReady = (): void => {
        switch (state.case) {
            case "starting": {
                const { proc, exited, opened, deadline } = state;
                clearTimeout(deadline);
                state = { case: "serving", proc, exited };
                opened.resolve(undefined);
                break;
            }
            case "stopping":
                clearTimeout(state.deadline);
                state = { ...state, deadline: killAfterGrace(state.proc) };
                break;
            case "stopped":
            case "serving":
                break;
        }
    };

    const handleFailed = (reason: string): void => {
        switch (state.case) {
            case "starting":
                abandonOpen(state, reason);
                break;
            case "stopping":
                clearTimeout(state.deadline);
                state.proc.kill();
                break;
            case "stopped":
            case "serving":
                break;
        }
    };

    const handleExit = (code: number): void => {
        const ended = state;
        state = { case: "stopped" };
        switch (ended.case) {
            case "starting":
                clearTimeout(ended.deadline);
                ended.opened.reject(
                    new Error(`engine exited before ready (code ${code})`),
                );
                break;
            case "serving":
                appendDesktopLog(`engine exited after ready with code ${code}`);
                exitListener?.(`the engine exited with code ${code}`);
                break;
            case "stopping":
                clearTimeout(ended.deadline);
                break;
            case "stopped":
                break;
        }
    };

    return {
        onExit: (listener) => {
            exitListener = listener;
        },
        connect: (port) => {
            if (state.case === "serving") {
                post(state.proc, { type: "connect" }, [port]);
            } else {
                port.close();
            }
        },
        start: async () => {
            if (state.case !== "stopped") {
                throw new Error("engine already running");
            }
            const proc = utilityProcess.fork(
                path.join(__dirname, "engine-host.cjs"),
                [addonPath(), app.getPath("userData")],
                { serviceName: "Lemma Engine", stdio: "inherit" },
            );
            const exit = Promise.withResolvers<undefined>();
            const opened = Promise.withResolvers<undefined>();
            state = {
                case: "starting",
                proc,
                exited: exit.promise,
                opened,
                deadline: setTimeout(expireOpen, READY_TIMEOUT_MS),
            };
            proc.on("message", (message: HostEvent) => {
                if (message.type === "ready") {
                    handleReady();
                } else {
                    handleFailed(message.reason);
                }
            });
            proc.on("exit", (code) => {
                handleExit(code);
                exit.resolve(undefined);
            });
            await opened.promise;
        },
        stop: () => {
            switch (state.case) {
                case "stopped":
                    return Promise.resolve();
                case "stopping":
                    return state.exited;
                case "starting": {
                    const { proc, exited, opened, deadline } = state;
                    state = { case: "stopping", proc, exited, deadline };
                    opened.reject(new Error("engine stopped before ready"));
                    post(proc, { type: "stop" }, []);
                    return exited;
                }
                case "serving": {
                    const { proc, exited } = state;
                    const deadline = killAfterGrace(proc);
                    state = { case: "stopping", proc, exited, deadline };
                    post(proc, { type: "stop" }, []);
                    return exited;
                }
            }
        },
    };
}
