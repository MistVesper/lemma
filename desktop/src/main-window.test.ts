import fs from "node:fs";
import path from "node:path";
import type { BrowserWindowConstructorOptions } from "electron";
import { beforeEach, expect, it, vi } from "vitest";

type Handler = (event: { preventDefault: () => void }, url: string) => void;

const mocks = vi.hoisted(() => ({
    options: vi.fn<(options: BrowserWindowConstructorOptions) => void>(),
    contents: new Map<string, Handler>(),
    openHandler: vi.fn<(details: { url: string }) => { action: string }>(),
    getURL: vi.fn<() => string>(),
    loadURL: vi.fn<(url: string) => Promise<void>>(),
    setTitleBarOverlay: vi.fn<(overlay: object) => void>(),
    openExternal: vi.fn<(url: string) => Promise<void>>(),
    showMessageBoxSync: vi.fn<(window: unknown, options: object) => number>(),
    getLocale: vi.fn<() => string>(),
    nativeTheme: { shouldUseDarkColors: false },
}));

vi.mock("electron", () => ({
    app: { getLocale: mocks.getLocale, getPath: () => "/user-data" },
    BrowserWindow: class {
        webContents = {
            setWindowOpenHandler: (
                handler: (details: { url: string }) => { action: string },
            ) => mocks.openHandler.mockImplementation(handler),
            on: (name: string, handler: Handler) =>
                mocks.contents.set(name, handler),
            getURL: mocks.getURL,
        };

        isDestroyed = () => false;
        loadURL = mocks.loadURL;
        setTitleBarOverlay = mocks.setTitleBarOverlay;

        constructor(options: BrowserWindowConstructorOptions) {
            mocks.options(options);
        }
    },
    dialog: { showMessageBoxSync: mocks.showMessageBoxSync },
    nativeTheme: mocks.nativeTheme,
    net: {},
    protocol: {},
    shell: { openExternal: mocks.openExternal },
}));

const onRestart = vi.fn<() => void>();
const dropsEdits = vi.fn<() => boolean>();

const open = async () => {
    vi.resetModules();
    const mainWindow = await import("./main-window");
    const window = mainWindow.createWindow({ dropsEdits, onRestart });
    return { ...mainWindow, window };
};

/** Fires a page event and tells whether its default was prevented. */
const fire = (name: string, url = ""): boolean => {
    const preventDefault = vi.fn<() => void>();
    mocks.contents.get(name)?.({ preventDefault }, url);
    return preventDefault.mock.calls.length > 0;
};

const loadedPage = (): string =>
    decodeURIComponent(mocks.loadURL.mock.lastCall?.[0] ?? "");

beforeEach(() => {
    vi.resetAllMocks();
    mocks.contents.clear();
    mocks.nativeTheme.shouldUseDarkColors = false;
    mocks.getLocale.mockReturnValue("en-US");
    mocks.getURL.mockReturnValue("app://lemma/");
    mocks.loadURL.mockResolvedValue();
    mocks.openExternal.mockResolvedValue();
});

it("keeps the window at least 640 by 480 with the default page isolation", async () => {
    await open();

    const options = mocks.options.mock.lastCall?.[0];
    expect(options).toMatchObject({ minWidth: 640, minHeight: 480 });
    expect(options?.webPreferences).toEqual({
        preload: path.join(__dirname, "preload.cjs"),
    });
});

