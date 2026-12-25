import path from "node:path";
import { BrowserWindow, nativeTheme, shell } from "electron";

import { APP_ORIGIN } from "./app-origin";
import { isAppUrl } from "./app-protocol";
import { fatalPageDataUrl } from "./fatal-page";
import { themeColors } from "./gen/theme-colors";
import { TITLEBAR_HEIGHT } from "./titlebar";
import type { TitleBarTheme } from "./titlebar";

const LOOPBACK_HOSTS = new Set(["localhost", "127.0.0.1", "[::1]"]);

export const loadFatalPage = (window: BrowserWindow | null, detail: string) => {
    if (window === null || window.isDestroyed()) {
        return;
    }
    const colors =
        themeColors[nativeTheme.shouldUseDarkColors ? "dark" : "light"];
    window.loadURL(fatalPageDataUrl(detail, colors)).catch((err: unknown) => {
        console.error("fatal page failed to load:", err);
    });
};

export const loadApp = (window: BrowserWindow | null) => {
    if (window === null || window.isDestroyed()) {
        return;
    }
    window.loadURL(`${APP_ORIGIN}/`).catch((err: unknown) => {
        console.error("app page failed to load:", err);
    });
};

export const titleBarOverlay = (theme: TitleBarTheme) => ({
    color: themeColors[theme].background,
    symbolColor: themeColors[theme].foreground,
    height: TITLEBAR_HEIGHT,
});

export const isTitleBarTheme = (value: unknown): value is TitleBarTheme =>
    value === "light" || value === "dark";

export const createWindow = () => {
    const theme = nativeTheme.shouldUseDarkColors ? "dark" : "light";
    const window = new BrowserWindow({
        width: 1280,
        height: 800,
        minWidth: 640,
        minHeight: 480,
        backgroundColor: themeColors[theme].background,
        titleBarStyle: "hidden",
        titleBarOverlay: titleBarOverlay(theme),
        ...(process.platform === "darwin"
            ? {}
            : { icon: path.join(__dirname, "..", "..", "icons", "icon.png") }),
        webPreferences: { preload: path.join(__dirname, "preload.cjs") },
    });

    window.webContents.setWindowOpenHandler(({ url }) => {
        openExternalLink(url);
        return { action: "deny" };
    });
    window.webContents.on("will-navigate", (event, url) => {
        if (!isAppUrl(url)) {
            event.preventDefault();
            openExternalLink(url);
        }
    });

    window.webContents.on("before-input-event", (_event, input) => {
        if (input.type !== "keyDown") {
            return;
        }
        const devtoolsKey =
            input.key === "F12" ||
            ((input.control || input.meta) &&
                input.shift &&
                input.key.toLowerCase() === "i");
        if (devtoolsKey) {
            window.webContents.toggleDevTools();
        }
    });
    return window;
};

const openExternalLink = (url: string) => {
    const target = URL.parse(url);
    if (target === null) {
        return;
    }
    const { hostname, protocol } = target;
    const local =
        LOOPBACK_HOSTS.has(hostname) || hostname.endsWith(".localhost");
    if (protocol === "https:" || (protocol === "http:" && local)) {
        void shell.openExternal(url);
    }
};
