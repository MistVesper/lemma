import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { EngineEndpoint } from "./engine";

interface AppEvent {
    preventDefault: () => void;
}

type AppHandler = (event: AppEvent) => void;

interface FakeWindow {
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
            endpoint: vi.fn<() => EngineEndpoint | null>(),
            start: vi.fn<() => Promise<EngineEndpoint>>(),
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
}));

vi.mock("electron-squirrel-startup", () => ({ default: false }));

vi.mock("./app-protocol", () => ({
    registerAppScheme: mocks.registerAppScheme,
    serveApp: mocks.serveApp,
}));

vi.mock("./engine", () => ({ createEngineProcess: () => mocks.engine }));

vi.mock("./main-window", () => ({
    createWindow: mocks.createWindow,
    isTitleBarState: () => true,
    loadApp: mocks.loadApp,
    loadFatalPage: mocks.loadFatalPage,
    titleBarOverlay: vi.fn<() => Record<string, unknown>>(),
}));

vi.mock("./pick-directory", () => ({ pickDirectory: mocks.pickDirectory }));

const fakeWindow = (): FakeWindow => ({
    on: vi.fn<(event: string, listener: () => void) => void>(),
    isDestroyed: () => false,
});

const quitEvent = (): AppEvent => ({ preventDefault: vi.fn<() => void>() });

let opening: PromiseWithResolvers<EngineEndpoint>;
let window: FakeWindow;

beforeEach(() => {
    vi.resetModules();
    mocks.handlers.clear();
    window = fakeWindow();
    opening = Promise.withResolvers<EngineEndpoint>();
    mocks.createWindow.mockReturnValue(window);
    mocks.engine.start.mockReturnValue(opening.promise);
    mocks.engine.stop.mockResolvedValue(undefined);
    mocks.engine.endpoint.mockReturnValue(null);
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
    opening.resolve({ baseUrl: "http://127.0.0.1:51234", token: "token" });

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
