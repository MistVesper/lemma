import { EventEmitter } from "node:events";
import path from "node:path";
import { MessageChannelMain } from "electron";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { createEngineProcess } from "./engine";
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
    MessageChannelMain: class {
        port1 = { close: () => {} };
    },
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

const READY = { type: "ready" };

const fakePort = () => {
    const port = new MessageChannelMain().port1;
    return { port, close: vi.spyOn(port, "close") };
};

let proc: FakeUtility;
let engine: ReturnType<typeof createEngineProcess>;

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
    const started = engine.start();
    proc.emit("message", READY);
    await started;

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
});

it("rejects and kills the engine when it does not report readiness within 10s", async () => {
    vi.useFakeTimers();
    const started = engine.start();
    vi.advanceTimersByTime(10_000);

    await expect(started).rejects.toThrow("within 10s");
    expect(proc.kill).toHaveBeenCalled();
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

it("notifies the exit listener when a ready engine crashes", async () => {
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

    expect(await failure).toEqual(new Error("engine stopped before ready"));
    expect(exits).toEqual([]);
});

/** Starts and stops the engine before it is ready, collecting any crash. */
const stopWhileOpening = () => {
    vi.useFakeTimers();
    const onCrash = vi.fn<(detail: string) => void>();
    engine.onExit(onCrash);
    const failure = engine.start().catch((err: unknown) => err);
    const onStopped = vi.fn<() => void>();
    const stopped = engine.stop().then(onStopped);
    return { failure, stopped, onStopped, onCrash };
};

it("does not serve or report a crash when readiness crosses a stop", async () => {
    const { failure, stopped, onCrash } = stopWhileOpening();
    proc.emit("message", READY);
    expect(await failure).toEqual(new Error("engine stopped before ready"));
    const { port, close } = fakePort();
    engine.connect(port);
    expect(close).toHaveBeenCalledOnce();

    proc.emit("exit", 0);
    await stopped;

    expect(proc.kill).not.toHaveBeenCalled();
    expect(onCrash).not.toHaveBeenCalled();
    expect(vi.getTimerCount()).toBe(0);
});

it("kills an engine that hangs after its readiness crossed a stop", async () => {
    const { stopped, onStopped } = stopWhileOpening();
    await vi.advanceTimersByTimeAsync(9000);
    proc.emit("message", READY);

    await vi.advanceTimersByTimeAsync(4999);
    expect(proc.kill).not.toHaveBeenCalled();
    expect(onStopped).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    await stopped;

    expect(proc.kill).toHaveBeenCalledOnce();
    expect(mocks.appendDesktopLog).toHaveBeenCalledExactlyOnceWith(
        "engine killed after the 5000ms stop grace period",
    );
});

it("kills a stopped engine that neither opens nor exits within 10s", async () => {
    const { stopped } = stopWhileOpening();

    await vi.advanceTimersByTimeAsync(9999);
    expect(proc.kill).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    await stopped;

    expect(proc.kill).toHaveBeenCalledOnce();
});

it("kills a stopped engine at once when it fails to open", async () => {
    const { stopped } = stopWhileOpening();

    proc.emit("message", { type: "failed", reason: "locked" });
    await stopped;

    expect(proc.kill).toHaveBeenCalledOnce();
    expect(vi.getTimerCount()).toBe(0);
});

it("resolves every stop only once the killed process has exited", async () => {
    const started = engine.start();
    proc.emit("message", READY);
    await started;
    vi.useFakeTimers();
    proc.kill.mockReturnValue(true);
    const onStopped = vi.fn<() => void>();

    const stopped = [engine.stop(), engine.stop()].map((stop) =>
        stop.then(onStopped),
    );
    expect(proc.postMessage).toHaveBeenCalledOnce();
    await vi.advanceTimersByTimeAsync(5000);
    expect(proc.kill).toHaveBeenCalledOnce();
    expect(onStopped).not.toHaveBeenCalled();
    proc.emit("exit", 1);
    await Promise.all(stopped);

    expect(onStopped).toHaveBeenCalledTimes(2);
});

it("starts again once a stopped engine has exited", async () => {
    const { stopped } = stopWhileOpening();
    await expect(engine.start()).rejects.toThrow("engine already running");
    proc.emit("exit", 0);
    await stopped;

    const restarted = engine.start();
    proc.emit("message", READY);
    await restarted;

    expect(mocks.fork).toHaveBeenCalledTimes(2);
});

it("passes the port of a client to a ready engine", async () => {
    const started = engine.start();
    proc.emit("message", READY);
    await started;
    const { port, close } = fakePort();

    engine.connect(port);

    expect(proc.postMessage).toHaveBeenCalledExactlyOnceWith(
        { type: "connect" },
        [port],
    );
    expect(close).not.toHaveBeenCalled();
});

it("closes the port of a client while no ready engine runs", async () => {
    const early = fakePort();
    engine.connect(early.port);
    const started = engine.start();
    const opening = fakePort();
    engine.connect(opening.port);
    proc.emit("message", READY);
    await started;
    const stopped = engine.stop();
    const stopping = fakePort();
    engine.connect(stopping.port);
    proc.emit("exit", 0);
    await stopped;
    const late = fakePort();
    engine.connect(late.port);

    for (const { close } of [early, opening, stopping, late]) {
        expect(close).toHaveBeenCalledOnce();
    }
    expect(proc.postMessage).toHaveBeenCalledExactlyOnceWith(
        { type: "stop" },
        [],
    );
});
