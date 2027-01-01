import {
    app,
    BrowserWindow,
    ipcMain,
    Menu,
    MessageChannelMain,
} from "electron";
import type { WebFrameMain } from "electron";

import { isAppUrl, registerAppScheme, serveApp } from "./app-protocol";
import { appendDesktopLog } from "./desktop-log";
import { createEngineProcess } from "./engine";
import {
    createWindow,
    isTitleBarTheme,
    loadApp,
    loadFatalPage,
    paintTitleBar,
} from "./main-window";
import type { EngineFailure } from "./main-window";
import { handleSquirrelStartup } from "./squirrel";

/** The engine as the main process sees it, from the launch to the quit. */
type MainEngineState =
    /** `ready` resolves once the start succeeded, failed, or was given up. */
    | { phase: "booting"; ready: Promise<void> }
    | { phase: "running" }
    | { phase: "failed"; failure: EngineFailure }
    | { phase: "stopping" };

if (app.isPackaged) {
    app.commandLine.removeSwitch("remote-debugging-port");
    app.commandLine.removeSwitch("remote-debugging-pipe");
}

registerAppScheme();

const engine = createEngineProcess();
let mainWindow: BrowserWindow | null = null;
const booted = Promise.withResolvers<undefined>();
let engineState: MainEngineState = { phase: "booting", ready: booted.promise };

const activeWindow = (): BrowserWindow | null =>
    mainWindow !== null && !mainWindow.isDestroyed() ? mainWindow : null;

ipcMain.on("set-titlebar", (_event, theme: unknown) => {
    if (!isTitleBarTheme(theme)) {
        console.error("titlebar theme rejected:", theme);
        return;
    }
    const window = activeWindow();
    if (window !== null) {
        paintTitleBar(window, theme);
    }
});

const isAppPage = (frame: WebFrameMain): boolean =>
    frame === activeWindow()?.webContents.mainFrame && isAppUrl(frame.url);

const connectPage = async (frame: WebFrameMain | null): Promise<void> => {
    if (frame === null || !isAppPage(frame)) {
        console.error("engine connection refused:", frame?.url);
        return;
    }
    if (engineState.phase === "booting") {
        await engineState.ready;
        if (frame.isDestroyed() || !isAppPage(frame)) {
            return;
        }
    }
    const { port1, port2 } = new MessageChannelMain();
    engine.connect(port1);
    frame.postMessage("engine-port", null, [port2]);
};

ipcMain.on("connect-engine", ({ senderFrame }) => {
    void connectPage(senderFrame);
});

engine.onExit((detail) => {
    if (engineState.phase === "stopping") {
        return;
    }
    const failure: EngineFailure = { phase: "run", detail };
    engineState = { phase: "failed", failure };
    loadFatalPage(activeWindow(), failure);
});

ipcMain.on("toggle-maximize", () => {
    const window = activeWindow();
    if (window === null) {
        return;
    }
    if (window.isMaximized()) {
        window.unmaximize();
    } else {
        window.maximize();
    }
});

const loadWhenReady = async (window: BrowserWindow): Promise<void> => {
    if (engineState.phase === "booting") {
        await engineState.ready;
    }
    switch (engineState.phase) {
        case "running":
            loadApp(window);
            break;
        case "failed":
            loadFatalPage(window, engineState.failure);
            break;
        case "booting":
        case "stopping":
            break;
    }
};

const openWindow = () => {
    const window = createWindow({
        dropsEdits: () =>
            engineState.phase === "stopping" || engineState.phase === "failed",
        onRestart: () => {
            app.relaunch();
            app.quit();
        },
    });
    mainWindow = window;
    window.on("closed", () => {
        if (mainWindow === window) {
            mainWindow = null;
        }
    });
    void loadWhenReady(window);
};

const startEngine = async (): Promise<void> => {
    const outcome = await engine.start().then(
        (): MainEngineState => ({ phase: "running" }),
        (err: unknown): MainEngineState => ({
            phase: "failed",
            failure: {
                phase: "start",
                detail: err instanceof Error ? err.message : String(err),
            },
        }),
    );
    if (engineState.phase === "booting") {
        engineState = outcome;
        if (outcome.phase === "failed") {
            appendDesktopLog(`engine start failed: ${outcome.failure.detail}`);
        }
    }
    booted.resolve(undefined);
};

const boot = () => {
    serveApp();
    void startEngine();
    openWindow();
    app.on("activate", () => {
        if (BrowserWindow.getAllWindows().length === 0) {
            openWindow();
        }
    });
};

const startApp = (): void => {
    if (!app.requestSingleInstanceLock()) {
        app.quit();
        return;
    }

    app.on("second-instance", () => {
        const window = activeWindow();
        if (window !== null) {
            if (window.isMinimized()) {
                window.restore();
            }
            window.focus();
        }
    });

    app.on("ready", () => {
        Menu.setApplicationMenu(null);
        boot();
    });

    app.on("will-quit", (event) => {
        if (engineState.phase === "stopping") {
            return;
        }
        event.preventDefault();
        engineState = { phase: "stopping" };
        engine
            .stop()
            .catch((err: unknown) => {
                console.error("engine stop failed:", err);
            })
            .finally(() => app.quit());
    });

    app.on("window-all-closed", () => {
        if (process.platform !== "darwin") {
            app.quit();
        }
    });
};

if (
    !handleSquirrelStartup(
        () => app.quit(),
        process.platform,
        process.argv,
        process.execPath,
    )
) {
    startApp();
}
