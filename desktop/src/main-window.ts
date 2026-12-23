import path from "node:path";
import { BrowserWindow, nativeTheme, shell } from "electron";

import { APP_ORIGIN } from "./app-origin";
import { isAppUrl } from "./app-protocol";
import { fatalPageDataUrl } from "./fatal-page";
import { themeColors } from "./gen/theme-colors";
import { TITLEBAR_HEIGHT } from "./titlebar";
import type { TitleBarState } from "./titlebar";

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

export const titleBarOverlay = (state: TitleBarState) => ({
    color: themeColors[state.theme][state.surface],
    symbolColor: themeColors[state.theme].foreground,
    height: TITLEBAR_HEIGHT,
});

export const isTitleBarState = (value: unknown): value is TitleBarState =>
    typeof value === "object" &&
    value !== null &&
    "theme" in value &&
    (value.theme === "light" || value.theme === "dark") &&
    "surface" in value &&
    (value.surface === "sidebar" || value.surface === "background");

export const createWindow = () => {
    const initialState = initialTitleBarState();
    const window = new BrowserWindow({
        width: 1280,
        height: 800,
        backgroundColor: themeColors[initialState.theme].background,
        titleBarStyle: "hidden",
        titleBarOverlay: titleBarOverlay(initialState),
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

const initialTitleBarState = (): TitleBarState => ({
    theme: nativeTheme.shouldUseDarkColors ? "dark" : "light",
    surface: "background",
});

const openExternalLink = (url: string) => {
    if (URL.parse(url)?.protocol === "https:") {
        void shell.openExternal(url);
    }
};
