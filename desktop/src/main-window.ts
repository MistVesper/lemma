import path from "node:path";
import { BrowserWindow, dialog, nativeTheme, shell } from "electron";

import { APP_ORIGIN } from "./app-origin";
import { isAppUrl } from "./app-protocol";
import { logDirectory } from "./desktop-log";
import { fatalPageDataUrl, RESTART_URL } from "./fatal-page";
import { themeColors } from "./gen/theme-colors";
import { systemMessages } from "./messages";
import { TITLEBAR_HEIGHT } from "./titlebar";
import type { PageTheme, TitleBarTheme } from "./titlebar";

/** Why the engine is not running. */
export interface EngineFailure {
    readonly phase: "start" | "run";
    readonly detail: string;
}

interface WindowOptions {
    /** Whether the window may drop unsaved edits of its page unasked. */
    dropsEdits: () => boolean;
    /** Called when the user picks restart on the fatal page. */
    onRestart: () => void;
}

/** Opacity of the black scrim over each theme, `scrim` in design/tokens.json. */
export const SCRIM_OPACITY: Record<PageTheme, number> = {
    light: 0.32,
    dark: 0.5,
};

const LOOPBACK_HOSTS = new Set(["localhost", "127.0.0.1", "[::1]"]);

let pageTheme: PageTheme | null = null;

export const loadFatalPage = (
    window: BrowserWindow | null,
    { phase, detail }: EngineFailure,
) => {
    if (window === null || window.isDestroyed()) {
        return;
    }
    const { language, common } = systemMessages();
    const theme = pageTheme ?? systemTheme();
    const url = fatalPageDataUrl(
        {
            language,
            title:
                phase === "start"
                    ? common.engineStartFailed
                    : common.engineStopped,
            hint: common.engineFailureHint,
            detail,
            logLabel: common.logDirectory,
            logDirectory: logDirectory(),
            restartLabel: common.restart,
        },
        themeColors[theme],
    );
    paintTitleBar(window, theme);
    window.loadURL(url).catch((err: unknown) => {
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

/** Colors the window controls for the page and remembers the page's theme. */
export const paintTitleBar = (window: BrowserWindow, theme: TitleBarTheme) => {
    pageTheme = pageThemeOf(theme);
    try {
        window.setTitleBarOverlay(titleBarOverlay(theme));
    } catch (err) {
        console.error("titlebar overlay rejected:", theme, err);
    }
};

export const isTitleBarTheme = (value: unknown): value is TitleBarTheme =>
    value === "light" ||
    value === "dark" ||
    value === "light-dimmed" ||
    value === "dark-dimmed";

export const createWindow = ({ dropsEdits, onRestart }: WindowOptions) => {
    const theme = systemTheme();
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
        if (
            url === RESTART_URL &&
            window.webContents.getURL().startsWith("data:")
        ) {
            event.preventDefault();
            onRestart();
        } else if (!isAppUrl(url)) {
            event.preventDefault();
            openExternalLink(url);
        }
    });
    window.webContents.on("will-prevent-unload", (event) => {
        if (dropsEdits() || confirmDiscard(window)) {
            event.preventDefault();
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

const systemTheme = (): PageTheme =>
    nativeTheme.shouldUseDarkColors ? "dark" : "light";

const pageThemeOf = (theme: TitleBarTheme): PageTheme =>
    theme === "dark" || theme === "dark-dimmed" ? "dark" : "light";

const titleBarOverlay = (theme: TitleBarTheme) => {
    const page = pageThemeOf(theme);
    const { background, foreground } = themeColors[page];
    const opacity = theme === page ? 0 : SCRIM_OPACITY[page];
    return {
        color: underScrim(background, opacity),
        symbolColor: underScrim(foreground, opacity),
        height: TITLEBAR_HEIGHT,
    };
};

/** The `#rrggbb` color under a black scrim of `opacity`. */
const underScrim = (color: string, opacity: number): string =>
    `#${[1, 3, 5]
        .map((start) =>
            Math.round(
                Number.parseInt(color.slice(start, start + 2), 16) *
                    (1 - opacity),
            )
                .toString(16)
                .padStart(2, "0"),
        )
        .join("")}`;

/** Asks whether to close the page over its unsaved edits, as browsers do. */
const confirmDiscard = (window: BrowserWindow): boolean => {
    const { common, provider } = systemMessages();
    const discard = dialog.showMessageBoxSync(window, {
        type: "question",
        message: provider.discardTitle,
        detail: common.discardChangesDesc,
        buttons: [provider.discard, provider.keepEditing],
        defaultId: 1,
        cancelId: 1,
        noLink: true,
    });
    return discard === 0;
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
