import { EventEmitter } from "node:events";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { MockInstance } from "vitest";

type FakeParentPort = EventEmitter & {
    postMessage: ReturnType<typeof vi.fn<(message: unknown) => void>>;
    send: (data: unknown, ports?: FakePort[]) => void;
};

type FakePort = EventEmitter & {
    start: ReturnType<typeof vi.fn<() => void>>;
    postMessage: ReturnType<typeof vi.fn<(message: unknown) => void>>;
    close: ReturnType<typeof vi.fn<() => void>>;
};

interface ParentEvent {
    data: unknown;
    ports: FakePort[];
}

interface FakeConnection {
    send: ReturnType<typeof vi.fn<(line: string) => void>>;
    close: ReturnType<typeof vi.fn<() => void>>;
}

type OnFrame = (line: string | null) => void;

interface FakeEngine {
    connection: FakeConnection;
    connect: ReturnType<typeof vi.fn<(onFrame: OnFrame) => FakeConnection>>;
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
    const queued: ParentEvent[] = [];
    const publish = (event: ParentEvent): void => {
        queueMicrotask(() => {
            emitter.emit("message", event);
        });
    };
    const deliver = (event: ParentEvent): void => {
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
        send: (data: unknown, ports: FakePort[] = []) => {
            deliver({ data, ports });
        },
    });
};

const fakePort = (): FakePort => {
    // oxlint-disable-next-line unicorn/prefer-event-target -- fakes Electron MessagePortMain, an EventEmitter API
    const emitter = new EventEmitter();
    return Object.assign(emitter, {
        start: vi.fn<() => void>(),
        postMessage: vi.fn<(message: unknown) => void>(),
        close: vi.fn<() => void>(() => {
            emitter.emit("close");
        }),
    });
};

const fakeAddon = (): FakeAddon => {
    const connection: FakeConnection = {
        send: vi.fn<(line: string) => void>(),
        close: vi.fn<() => void>(),
    };
    const engine: FakeEngine = {
        connection,
        connect: vi.fn<(onFrame: OnFrame) => FakeConnection>(() => connection),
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
        expect(port.postMessage).toHaveBeenCalledWith({ type: "ready" });
    });
    port.send({ type: "stop" });

    await vi.waitFor(() => {
        expect(exit).toHaveBeenCalledWith(0);
    });
    expect(addon.engine.shutdown).toHaveBeenCalled();
    expect(addon.engine.close).toHaveBeenCalled();
});

it("rejects an unknown command and keeps the engine open", async () => {
    const port = fakeParentPort();
    const addon = fakeAddon();
    const exit = await startHost(port, addon);
    const log = vi.spyOn(console, "error").mockReturnValue(undefined);

    port.send({ type: "resume" });
    addon.opening.resolve(addon.engine);

    await vi.waitFor(() => {
        expect(port.postMessage).toHaveBeenCalledWith({ type: "ready" });
    });
    expect(log).toHaveBeenCalledWith("engine host command rejected:", {
        type: "resume",
    });
    expect(exit).not.toHaveBeenCalled();
    expect(addon.engine.close).not.toHaveBeenCalled();
});

const startReadyHost = async (): Promise<{
    parent: FakeParentPort;
    engine: FakeEngine;
}> => {
    const parent = fakeParentPort();
    const addon = fakeAddon();
    await startHost(parent, addon);
    addon.opening.resolve(addon.engine);
    await vi.waitFor(() => {
        expect(parent.postMessage).toHaveBeenCalledWith({ type: "ready" });
    });
    return { parent, engine: addon.engine };
};

const connectClient = async (
    parent: FakeParentPort,
    engine: FakeEngine,
): Promise<{ client: FakePort; onFrame: OnFrame }> => {
    const client = fakePort();
    parent.send({ type: "connect" }, [client]);
    await vi.waitFor(() => {
        expect(client.start).toHaveBeenCalledOnce();
    });
    const onFrame = engine.connect.mock.lastCall?.[0];
    if (onFrame === undefined) {
        throw new Error("the engine has no connection");
    }
    return { client, onFrame };
};

it("carries lines between the port of a client and its engine connection", async () => {
    const { parent, engine } = await startReadyHost();
    const { client, onFrame } = await connectClient(parent, engine);

    client.emit("message", { data: '{"id":1,"method":"listSessions"}' });
    onFrame('{"id":1,"result":{"case":"listSessions","value":[]}}');

    expect(engine.connection.send).toHaveBeenCalledExactlyOnceWith(
        '{"id":1,"method":"listSessions"}',
    );
    expect(client.postMessage).toHaveBeenCalledExactlyOnceWith(
        '{"id":1,"result":{"case":"listSessions","value":[]}}',
    );
    expect(client.close).not.toHaveBeenCalled();
});

it("closes the engine connection once when the port of its client closes", async () => {
    const { parent, engine } = await startReadyHost();
    const { client, onFrame } = await connectClient(parent, engine);

    client.emit("close");
    onFrame(null);

    expect(engine.connection.close).toHaveBeenCalledOnce();
});

it("closes the port of a client once when the engine ends its connection", async () => {
    const { parent, engine } = await startReadyHost();
    const { client, onFrame } = await connectClient(parent, engine);

    onFrame(null);

    expect(client.close).toHaveBeenCalledOnce();
    expect(engine.connection.close).toHaveBeenCalledOnce();
});

it("closes both ends of a connection that ends while it opens", async () => {
    const { parent, engine } = await startReadyHost();
    const client = fakePort();
    engine.connect.mockImplementationOnce((onFrame) => {
        onFrame(null);
        return engine.connection;
    });

    parent.send({ type: "connect" }, [client]);

    await vi.waitFor(() => {
        expect(engine.connection.close).toHaveBeenCalledOnce();
    });
    expect(client.close).toHaveBeenCalledOnce();
    expect(client.start).not.toHaveBeenCalled();
});

it("closes the port of a client while the engine is still opening", async () => {
    const parent = fakeParentPort();
    const addon = fakeAddon();
    await startHost(parent, addon);
    const client = fakePort();

    parent.send({ type: "connect" }, [client]);

    await vi.waitFor(() => {
        expect(client.close).toHaveBeenCalledOnce();
    });
    expect(addon.engine.connect).not.toHaveBeenCalled();
});
