import path from "node:path";
import type { BrowserWindowConstructorOptions } from "electron";
import { beforeEach, expect, it, vi } from "vitest";

import { themeColors } from "./gen/theme-colors";
import type { EngineFailure } from "./main-window";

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

const fatalPage = async (failure: EngineFailure): Promise<string> => {
    const { loadFatalPage, window } = await open();
    loadFatalPage(window, failure);
    return loadedPage();
};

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

it.each([
    "https://example.com/",
    "http://localhost:5173/",
    "http://127.0.0.1:8080/a",
    "http://[::1]:3000/",
    "http://app.localhost/",
])("opens %s in the system browser", async (url) => {
    await open();

    expect(mocks.openHandler({ url })).toEqual({ action: "deny" });
    expect(fire("will-navigate", url)).toBe(true);

    expect(mocks.openExternal.mock.calls).toEqual([[url], [url]]);
});

it.each([
    "http://example.com/",
    "http://localhost.example.com/",
    "http://notlocalhost/",
    "http://192.168.1.2/",
    "file:///etc/passwd",
    "javascript:alert(1)",
    "not a url",
])("opens %s nowhere", async (url) => {
    await open();

    expect(mocks.openHandler({ url })).toEqual({ action: "deny" });
    expect(fire("will-navigate", url)).toBe(true);

    expect(mocks.openExternal).not.toHaveBeenCalled();
});

it("restarts from the fatal page only", async () => {
    await open();
    const restartUrl = "app://lemma/restart";

    expect(fire("will-navigate", restartUrl)).toBe(false);
    expect(onRestart).not.toHaveBeenCalled();

    mocks.getURL.mockReturnValue("data:text/html,fatal");
    expect(fire("will-navigate", restartUrl)).toBe(true);
    expect(onRestart).toHaveBeenCalledOnce();
});

it("tells a failed start from an engine that stopped, with the log directory", async () => {
    const started = await fatalPage({ phase: "start", detail: "db: locked" });
    expect(started).toContain("Can&#39;t start the engine");
    expect(started).toContain("db: locked");
    expect(started).toContain(path.join("/user-data", "logs"));

    mocks.getLocale.mockReturnValue("zh-CN");
    const stopped = await fatalPage({ phase: "run", detail: "code 9" });
    expect(stopped).toContain("引擎意外停止");
    expect(stopped).toContain("重新启动");
});

it("paints the fatal page and its title bar in the last theme of the app", async () => {
    const { loadFatalPage, paintTitleBar, window } = await open();

    paintTitleBar(window, "dark-dimmed");
    expect(mocks.setTitleBarOverlay).toHaveBeenLastCalledWith({
        color: "#090909",
        symbolColor: "#797979",
        height: 40,
    });
    loadFatalPage(window, { phase: "run", detail: "code 9" });

    expect(mocks.setTitleBarOverlay).toHaveBeenLastCalledWith({
        color: "#121212",
        symbolColor: "#f2f2f2",
        height: 40,
    });
    expect(loadedPage()).toContain("background:#121212;color:#f2f2f2");
});

it("dims the title bar using the generated scrim opacity of each theme", async () => {
    const { paintTitleBar, window } = await open();

    expect(themeColors.light.scrimOpacity).toBe(0.32);
    expect(themeColors.dark.scrimOpacity).toBe(0.5);

    paintTitleBar(window, "light-dimmed");
    expect(mocks.setTitleBarOverlay).toHaveBeenLastCalledWith({
        color: "#adadad",
        symbolColor: "#101010",
        height: 40,
    });

    paintTitleBar(window, "dark-dimmed");
    expect(mocks.setTitleBarOverlay).toHaveBeenLastCalledWith({
        color: "#090909",
        symbolColor: "#797979",
        height: 40,
    });
});

it("asks before closing over unsaved edits unless the page is lost anyway", async () => {
    await open();

    mocks.showMessageBoxSync.mockReturnValue(1);
    expect(fire("will-prevent-unload")).toBe(false);
    expect(mocks.showMessageBoxSync.mock.lastCall?.[1]).toMatchObject({
        message: "Discard unsaved changes?",
        detail: "Unsaved changes on this page will be lost.",
        buttons: ["Discard", "Keep editing"],
    });
    mocks.showMessageBoxSync.mockReturnValue(0);
    expect(fire("will-prevent-unload")).toBe(true);
    expect(mocks.showMessageBoxSync).toHaveBeenCalledTimes(2);

    dropsEdits.mockReturnValue(true);
    expect(fire("will-prevent-unload")).toBe(true);
    expect(mocks.showMessageBoxSync).toHaveBeenCalledTimes(2);
});
