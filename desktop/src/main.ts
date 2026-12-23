import {
    app,
    BrowserWindow,
    ipcMain,
    Menu,
    MessageChannelMain,
} from "electron";
import started from "electron-squirrel-startup";

import { isAppUrl, registerAppScheme, serveApp } from "./app-protocol";
import { appendDesktopLog } from "./desktop-log";
import { createEngineProcess } from "./engine";
import {
    createWindow,
    isTitleBarTheme,
    loadApp,
    loadFatalPage,
    titleBarOverlay,
} from "./main-window";
import { pickDirectory } from "./pick-directory";

if (started) {
    app.quit();
}

const debugPort = process.env.LEMMA_DEBUG_PORT;
if (debugPort !== undefined && debugPort !== "") {
    app.commandLine.appendSwitch("remote-debugging-port", debugPort);
}

registerAppScheme();

const engine = createEngineProcess();
let mainWindow: BrowserWindow | null = null;
let engineStopping = false;

const activeWindow = (): BrowserWindow | null =>
    mainWindow !== null && !mainWindow.isDestroyed() ? mainWindow : null;

ipcMain.on("set-titlebar", (_event, theme: unknown) => {
    if (!isTitleBarTheme(theme)) {
        console.error("titlebar theme rejected:", theme);
        return;
    }
    const window = activeWindow();
    if (window === null) {
        return;
    }
    try {
        window.setTitleBarOverlay(titleBarOverlay(theme));
    } catch (err) {
        console.error("titlebar overlay rejected:", theme, err);
    }
});

ipcMain.on("connect-engine", ({ senderFrame }) => {
    if (
        senderFrame === null ||
        senderFrame !== activeWindow()?.webContents.mainFrame ||
        !isAppUrl(senderFrame.url)
    ) {
        console.error("engine connection refused:", senderFrame?.url);
        return;
    }
    const { port1, port2 } = new MessageChannelMain();
    engine.connect(port1);
    senderFrame.postMessage("engine-port", null, [port2]);
});

engine.onExit((detail) => {
    fatalDetail = detail;
    loadFatalPage(activeWindow(), detail);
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

ipcMain.handle("pick-directory", () => {
    const window = activeWindow();
    return window === null ? Promise.resolve(null) : pickDirectory(window);
});

let fatalDetail: string | null = null;
let engineStart: Promise<void> = Promise.resolve();

const loadWhenReady = async (window: BrowserWindow): Promise<void> => {
    await engineStart;
    if (engineStopping) {
        return;
    }
    if (fatalDetail === null) {
        loadApp(window);
    } else {
        loadFatalPage(window, fatalDetail);
    }
};

const openWindow = () => {
    const window = createWindow();
    mainWindow = window;
    window.on("closed", () => {
        if (mainWindow === window) {
            mainWindow = null;
        }
    });
    void loadWhenReady(window);
};

const startEngine = async (): Promise<void> => {
    try {
        await engine.start();
    } catch (err) {
        fatalDetail = err instanceof Error ? err.message : String(err);
        appendDesktopLog(`engine start failed: ${fatalDetail}`);
    }
};

const boot = () => {
    serveApp();
    engineStart = startEngine();
    openWindow();
    app.on("activate", () => {
        if (BrowserWindow.getAllWindows().length === 0) {
            openWindow();
        }
    });
};

const gotTheLock = app.requestSingleInstanceLock();

if (gotTheLock) {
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

    app.on("before-quit", (event) => {
        if (engineStopping) {
            return;
        }
        event.preventDefault();
        engineStopping = true;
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
} else {
    app.quit();
}
