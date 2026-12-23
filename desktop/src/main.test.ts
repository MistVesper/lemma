import { afterEach, beforeEach, expect, it, vi } from "vitest";

interface AppEvent {
    preventDefault: () => void;
}

type AppHandler = (event: AppEvent) => void;

interface FakeFrame {
    url: string;
    postMessage: ReturnType<
        typeof vi.fn<
            (channel: string, message: unknown, ports: unknown[]) => void
        >
    >;
}

type ConnectListener = (event: { senderFrame: FakeFrame | null }) => void;

interface FakeWindow {
    webContents: { mainFrame: FakeFrame };
    on: (event: string, listener: () => void) => void;
    isDestroyed: () => boolean;
}

const mocks = vi.hoisted(() => {
    const handlers = new Map<string, AppHandler>();
    return {
        handlers,
        app: {
            on: (name: string, handler: AppHandler) => {
                handlers.set(name, handler);
            },
            quit: vi.fn<() => void>(),
            requestSingleInstanceLock: vi.fn<() => boolean>(() => true),
            commandLine: {
                appendSwitch: vi.fn<(name: string, value?: string) => void>(),
            },
        },
        ipcMain: {
            on: vi.fn<
                (
                    channel: string,
                    listener: (event: unknown, ...args: unknown[]) => void,
                ) => void
            >(),
            handle: vi.fn<
                (
                    channel: string,
                    listener: (...args: unknown[]) => unknown,
                ) => void
            >(),
        },
        BrowserWindow: { getAllWindows: vi.fn<() => unknown[]>(() => []) },
        Menu: { setApplicationMenu: vi.fn<(menu: unknown) => void>() },
        engine: {
            onExit: vi.fn<(listener: (detail: string) => void) => void>(),
            connect: vi.fn<(port: unknown) => void>(),
            start: vi.fn<() => Promise<void>>(),
            stop: vi.fn<() => Promise<void>>(),
        },
        createWindow: vi.fn<() => FakeWindow>(),
        loadApp: vi.fn<(window: FakeWindow) => void>(),
        loadFatalPage:
            vi.fn<(window: FakeWindow | null, detail: string) => void>(),
        registerAppScheme: vi.fn<() => void>(),
        serveApp: vi.fn<() => void>(),
        pickDirectory: vi.fn<() => Promise<string | null>>(),
    };
});

vi.mock("electron", () => ({
    app: mocks.app,
    BrowserWindow: mocks.BrowserWindow,
    ipcMain: mocks.ipcMain,
    Menu: mocks.Menu,
    MessageChannelMain: class {
        port1 = "engine side";
        port2 = "page side";
    },
}));

vi.mock("electron-squirrel-startup", () => ({ default: false }));

vi.mock("./app-protocol", () => ({
    isAppUrl: (url: string) => url.startsWith("app://lemma/"),
    registerAppScheme: mocks.registerAppScheme,
    serveApp: mocks.serveApp,
}));

vi.mock("./engine", () => ({ createEngineProcess: () => mocks.engine }));

vi.mock("./main-window", () => ({
    createWindow: mocks.createWindow,
    isTitleBarTheme: () => true,
    loadApp: mocks.loadApp,
    loadFatalPage: mocks.loadFatalPage,
    titleBarOverlay: vi.fn<() => Record<string, unknown>>(),
}));

vi.mock("./pick-directory", () => ({ pickDirectory: mocks.pickDirectory }));

const fakeFrame = (url: string): FakeFrame => ({
    url,
    postMessage:
        vi.fn<(channel: string, message: unknown, ports: unknown[]) => void>(),
});

const fakeWindow = (): FakeWindow => ({
    webContents: { mainFrame: fakeFrame("app://lemma/sessions/1") },
    on: vi.fn<(event: string, listener: () => void) => void>(),
    isDestroyed: () => false,
});

const quitEvent = (): AppEvent => ({ preventDefault: vi.fn<() => void>() });

let opening: PromiseWithResolvers<undefined>;
let window: FakeWindow;

beforeEach(() => {
    vi.resetModules();
    mocks.handlers.clear();
    window = fakeWindow();
    opening = Promise.withResolvers<undefined>();
    mocks.createWindow.mockReturnValue(window);
    mocks.engine.start.mockReturnValue(opening.promise);
    mocks.engine.stop.mockResolvedValue(undefined);
});

afterEach(() => {
    vi.clearAllMocks();
});

const boot = async (): Promise<void> => {
    await import("./main");
    mocks.handlers.get("ready")?.(quitEvent());
};

it("loads the app once the engine is ready", async () => {
    await boot();
    opening.resolve(undefined);

    await vi.waitFor(() => {
        expect(mocks.loadApp).toHaveBeenCalledWith(window);
    });
    expect(mocks.loadFatalPage).not.toHaveBeenCalled();
});

it("loads the fatal page when the engine fails to start", async () => {
    await boot();
    opening.reject(new Error("open providers: locked"));

    await vi.waitFor(() => {
        expect(mocks.loadFatalPage).toHaveBeenCalledWith(
            window,
            "open providers: locked",
        );
    });
    expect(mocks.loadApp).not.toHaveBeenCalled();
});

it("loads no page when quitting while the engine is still starting", async () => {
    await boot();
    const event = quitEvent();

    mocks.handlers.get("before-quit")?.(event);
    opening.reject(new Error("engine exited before ready (code 0)"));

    await vi.waitFor(() => {
        expect(mocks.app.quit).toHaveBeenCalled();
    });
    expect(event.preventDefault).toHaveBeenCalled();
    expect(mocks.engine.stop).toHaveBeenCalled();
    expect(mocks.loadFatalPage).not.toHaveBeenCalled();
    expect(mocks.loadApp).not.toHaveBeenCalled();
});

const requestConnection = (senderFrame: FakeFrame | null): void => {
    const connect = mocks.ipcMain.on.mock.calls.find(
        ([channel]) => channel === "connect-engine",
    )?.[1] as ConnectListener | undefined;
    connect?.({ senderFrame });
};

it("hands the two ends of a channel to the engine and the app page", async () => {
    await boot();
    const page = window.webContents.mainFrame;

    requestConnection(page);

    expect(mocks.engine.connect).toHaveBeenCalledExactlyOnceWith("engine side");
    expect(page.postMessage).toHaveBeenCalledExactlyOnceWith(
        "engine-port",
        null,
        ["page side"],
    );
});

it("refuses to connect a frame that is not the app page of the window", async () => {
    const log = vi.spyOn(console, "error").mockReturnValue(undefined);
    await boot();
    const embedded = fakeFrame("app://lemma/sessions/1");
    const page = window.webContents.mainFrame;
    page.url = "data:text/html,fatal";

    requestConnection(embedded);
    requestConnection(page);
    requestConnection(null);

    expect(mocks.engine.connect).not.toHaveBeenCalled();
    expect(embedded.postMessage).not.toHaveBeenCalled();
    expect(page.postMessage).not.toHaveBeenCalled();
    expect(log.mock.calls).toEqual([
        ["engine connection refused:", "app://lemma/sessions/1"],
        ["engine connection refused:", "data:text/html,fatal"],
        ["engine connection refused:", undefined],
    ]);
    log.mockRestore();
});
