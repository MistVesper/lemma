import { EventEmitter } from "node:events";
import path from "node:path";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { createEngineProcess } from "./engine";
import type { EngineProcess } from "./engine";
import { addonFile } from "./engine-addon";

type FakeUtility = EventEmitter & {
    postMessage: ReturnType<
        typeof vi.fn<(message: unknown, transfer?: unknown[]) => void>
    >;
    kill: ReturnType<typeof vi.fn<() => boolean>>;
};

type ForkMock = (
    modulePath: string,
    args: string[],
    options: { serviceName: string },
) => FakeUtility;

const mocks = vi.hoisted(() => ({
    fork: vi.fn<ForkMock>(),
    app: { isPackaged: false, getPath: (name: string) => `/${name}` },
    appendDesktopLog: vi.fn<(message: string) => void>(),
}));

vi.mock("electron", () => ({
    app: mocks.app,
    utilityProcess: { fork: mocks.fork },
}));

vi.mock("./desktop-log", () => ({ appendDesktopLog: mocks.appendDesktopLog }));

const fakeUtility = (): FakeUtility => {
    // oxlint-disable-next-line unicorn/prefer-event-target -- fakes Electron UtilityProcess, an EventEmitter API
    const emitter = new EventEmitter();
    return Object.assign(emitter, {
        postMessage: vi.fn<(message: unknown, transfer?: unknown[]) => void>(),
        kill: vi.fn<() => boolean>(() => {
            emitter.emit("exit", 1);
            return true;
        }),
    });
};

const READY = { type: "ready", port: 51234, token: "secret-token-hex" };

let proc: FakeUtility;
let engine: EngineProcess;

beforeEach(() => {
    proc = fakeUtility();
    mocks.fork.mockReset().mockReturnValue(proc);
    mocks.appendDesktopLog.mockReset();
    engine = createEngineProcess();
});

afterEach(() => {
    proc.emit("exit", 0);
    vi.useRealTimers();
    vi.restoreAllMocks();
    delete process.env.LEMMA_ENGINE_PROFILE;
});

it("forks the engine host with the addon of the selected profile and userData", async () => {
    process.env.LEMMA_ENGINE_PROFILE = "release";
    expect(engine.endpoint()).toBeNull();
    const started = engine.start();
    proc.emit("message", READY);
    const endpoint = await started;

    expect(endpoint).toEqual({
        baseUrl: "http://127.0.0.1:51234",
        token: "secret-token-hex",
    });
    expect(engine.endpoint()).toEqual(endpoint);
    expect(mocks.fork).toHaveBeenCalledWith(
        expect.stringMatching(/engine-host\.cjs$/u),
        [expect.stringContaining(`${path.sep}release${path.sep}`), "/userData"],
        expect.anything(),
    );
});

it("loads the addon from the resources directory when packaged", async () => {
    mocks.app.isPackaged = true;
    Object.defineProperty(process, "resourcesPath", {
        value: "/resources",
        configurable: true,
    });
    const started = engine.start();
    proc.emit("message", READY);
    await started;
    mocks.app.isPackaged = false;

    expect(mocks.fork).toHaveBeenCalledWith(
        expect.anything(),
        [path.join("/resources", addonFile()), "/userData"],
        expect.anything(),
    );
});

it("rejects and kills the engine when it fails to open", async () => {
    const started = engine.start();
    proc.emit("message", { type: "failed", reason: "open providers: locked" });

    await expect(started).rejects.toThrow("open providers: locked");
    expect(proc.kill).toHaveBeenCalled();
    expect(engine.endpoint()).toBeNull();
});

it("logs and ignores malformed messages while waiting for readiness", async () => {
    vi.useFakeTimers();
    const log = vi.spyOn(console, "error").mockReturnValue(undefined);
    const started = engine.start();
    proc.emit("message", "ready");
    proc.emit("message", { type: "failed" });
    vi.advanceTimersByTime(10_000);

    await expect(started).rejects.toThrow("within 10s");
    expect(log.mock.calls).toEqual([
        ["engine message rejected:", "ready"],
        ["engine message rejected:", { type: "failed" }],
    ]);
});

it("rejects when the engine exits before announcing readiness", async () => {
    const started = engine.start();
    proc.emit("exit", 3);

    await expect(started).rejects.toThrow(
        "engine exited before ready (code 3)",
    );
    expect(mocks.appendDesktopLog).not.toHaveBeenCalled();
});

it("refuses a second start while the engine runs", async () => {
    const first = engine.start();
    proc.emit("message", READY);
    await first;

    await expect(engine.start()).rejects.toThrow("engine already running");
});

it("notifies the exit listener and clears the endpoint when a ready engine crashes", async () => {
    const supersededExit = vi.fn<(detail: string) => void>();
    engine.onExit(supersededExit);
    const exits: string[] = [];
    engine.onExit((detail) => {
        exits.push(detail);
    });
    const started = engine.start();
    proc.emit("message", READY);
    await started;
    proc.emit("exit", 9);

    expect(exits).toEqual(["the engine exited with code 9"]);
    expect(supersededExit).not.toHaveBeenCalled();
    expect(mocks.appendDesktopLog).toHaveBeenCalledWith(
        "engine exited after ready with code 9",
    );
    expect(engine.endpoint()).toBeNull();
});

it("asks the engine to stop and does not report the exit as a crash", async () => {
    const exits: string[] = [];
    engine.onExit((detail) => {
        exits.push(detail);
    });
    const started = engine.start();
    proc.emit("message", READY);
    await started;

    const stopped = engine.stop();
    expect(engine.endpoint()).toBeNull();
    expect(proc.postMessage).toHaveBeenCalledWith({ type: "stop" }, []);
    proc.emit("exit", 0);
    await stopped;

    expect(proc.kill).not.toHaveBeenCalled();
    expect(exits).toEqual([]);
    expect(mocks.appendDesktopLog).not.toHaveBeenCalled();
});

it("kills the engine when it outlives the 5s stop grace period", async () => {
    const started = engine.start();
    proc.emit("message", READY);
    await started;
    vi.useFakeTimers();

    const stopped = engine.stop();
    await vi.advanceTimersByTimeAsync(5000);
    await stopped;

    expect(proc.kill).toHaveBeenCalled();
    expect(mocks.appendDesktopLog).toHaveBeenCalledWith(
        "engine killed after the 5000ms stop grace period",
    );
});

it("returns at once when asked to stop an engine that is not running", async () => {
    await engine.stop();

    expect(mocks.fork).not.toHaveBeenCalled();
    expect(proc.postMessage).not.toHaveBeenCalled();
});

it("awaits an engine that is still opening instead of the stop grace period", async () => {
    vi.useFakeTimers();
    const exits: string[] = [];
    engine.onExit((detail) => {
        exits.push(detail);
    });
    const started = engine.start();
    const failure = started.catch((err: unknown) => err);

    const stopped = engine.stop();
    expect(proc.postMessage).toHaveBeenCalledWith({ type: "stop" }, []);
    await vi.advanceTimersByTimeAsync(5000);
    expect(proc.kill).not.toHaveBeenCalled();

    proc.emit("exit", 0);
    await stopped;

    expect(await failure).toEqual(
        new Error("engine exited before ready (code 0)"),
    );
    expect(exits).toEqual([]);
    expect(engine.endpoint()).toBeNull();
});

it("keeps the endpoint unpublished when the engine announces readiness after a stop", async () => {
    const exits: string[] = [];
    engine.onExit((detail) => {
        exits.push(detail);
    });
    const started = engine.start();
    const stopped = engine.stop();
    proc.emit("message", READY);
    await started;

    expect(engine.endpoint()).toBeNull();

    proc.emit("exit", 0);
    await stopped;

    expect(proc.kill).not.toHaveBeenCalled();
    expect(exits).toEqual([]);
});
