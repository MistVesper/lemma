import { EventEmitter } from "node:events";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { MockInstance } from "vitest";

type FakeParentPort = EventEmitter & {
    postMessage: ReturnType<typeof vi.fn<(message: unknown) => void>>;
    send: (data: unknown) => void;
};

interface FakeEngine {
    endpoint: () => { port: number; token: string };
    shutdown: ReturnType<typeof vi.fn<() => void>>;
    close: ReturnType<typeof vi.fn<() => Promise<void>>>;
}

interface FakeAddon {
    engine: FakeEngine;
    opening: PromiseWithResolvers<FakeEngine>;
    start: ReturnType<typeof vi.fn<(dataDir: string) => Promise<FakeEngine>>>;
}

type ExitSpy = MockInstance<typeof process.exit>;

const originalArgv = process.argv;

const fakeParentPort = (): FakeParentPort => {
    // oxlint-disable-next-line unicorn/prefer-event-target -- fakes Electron's parentPort, an EventEmitter API
    const emitter = new EventEmitter();
    const queued: { data: unknown }[] = [];
    const publish = (event: { data: unknown }): void => {
        queueMicrotask(() => {
            emitter.emit("message", event);
        });
    };
    const deliver = (event: { data: unknown }): void => {
        if (emitter.listenerCount("message") === 0) {
            queued.push(event);
            return;
        }
        publish(event);
    };
    emitter.on("newListener", (name) => {
        if (name !== "message" || emitter.listenerCount("message") > 0) {
            return;
        }
        for (const event of queued.splice(0)) {
            publish(event);
        }
    });
    return Object.assign(emitter, {
        postMessage: vi.fn<(message: unknown) => void>(),
        send: (data: unknown) => {
            deliver({ data });
        },
    });
};

const fakeAddon = (): FakeAddon => {
    const engine: FakeEngine = {
        endpoint: () => ({ port: 51234, token: "secret-token-hex" }),
        shutdown: vi.fn<() => void>(),
        close: vi.fn<() => Promise<void>>(() => Promise.resolve()),
    };
    const opening = Promise.withResolvers<FakeEngine>();
    return {
        engine,
        opening,
        start: vi.fn<(dataDir: string) => Promise<FakeEngine>>(
            () => opening.promise,
        ),
    };
};

const setExports = (target: object, addon: FakeAddon): void => {
    if (!("exports" in target)) {
        throw new Error("dlopen target has no exports");
    }
    target.exports = addon;
};

const startHost = async (
    port: FakeParentPort,
    addon: FakeAddon,
): Promise<ExitSpy> => {
    process.argv = [
        "node",
        "engine-host.cjs",
        "/addon/lemma_napi.dll",
        "/userData",
    ];
    Object.defineProperty(process, "parentPort", {
        value: port,
        configurable: true,
    });
    vi.spyOn(process, "dlopen").mockImplementation((target) => {
        setExports(target, addon);
    });
    const exit = vi
        .spyOn(process, "exit")
        .mockImplementation(vi.fn<typeof process.exit>());
    // The host runs on import, so it has to load after its fakes are installed.
    await import("./engine-host");
    return exit;
};

beforeEach(() => {
    vi.resetModules();
});

afterEach(() => {
    vi.restoreAllMocks();
    Reflect.deleteProperty(process, "parentPort");
    process.argv = originalArgv;
});

it("closes the engine without announcing readiness when a stop arrives while the engine opens", async () => {
    const port = fakeParentPort();
    const addon = fakeAddon();
    const exit = await startHost(port, addon);

    port.send({ type: "stop" });
    addon.opening.resolve(addon.engine);

    await vi.waitFor(() => {
        expect(exit).toHaveBeenCalledWith(0);
    });
    expect(port.postMessage).not.toHaveBeenCalled();
    expect(addon.engine.shutdown).toHaveBeenCalled();
    expect(addon.engine.close).toHaveBeenCalled();
});

it("announces readiness and closes when the stop arrives after the engine opened", async () => {
    const port = fakeParentPort();
    const addon = fakeAddon();
    const exit = await startHost(port, addon);
    addon.opening.resolve(addon.engine);

    await vi.waitFor(() => {
        expect(port.postMessage).toHaveBeenCalledWith({
            type: "ready",
            port: 51234,
            token: "secret-token-hex",
        });
    });
    port.send({ type: "stop" });

    await vi.waitFor(() => {
        expect(exit).toHaveBeenCalledWith(0);
    });
    expect(addon.engine.shutdown).toHaveBeenCalled();
    expect(addon.engine.close).toHaveBeenCalled();
});

it("rejects a command that is not a stop and keeps the engine open", async () => {
    const port = fakeParentPort();
    const addon = fakeAddon();
    const exit = await startHost(port, addon);
    const log = vi.spyOn(console, "error").mockReturnValue(undefined);

    port.send({ type: "resume" });
    addon.opening.resolve(addon.engine);

    await vi.waitFor(() => {
        expect(port.postMessage).toHaveBeenCalledWith({
            type: "ready",
            port: 51234,
            token: "secret-token-hex",
        });
    });
    expect(log).toHaveBeenCalledWith("engine host command rejected:", {
        type: "resume",
    });
    expect(exit).not.toHaveBeenCalled();
    expect(addon.engine.close).not.toHaveBeenCalled();
});
