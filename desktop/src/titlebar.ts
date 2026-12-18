/** Height in CSS pixels of the window's titlebar overlay. */
export const TITLEBAR_HEIGHT = 40;

/** Theme and surface that the window's titlebar overlay follows. */
export interface TitleBarState {
    theme: "light" | "dark";
    surface: "sidebar" | "background";
}

/**
 * The API the desktop preload exposes to the web client as
 * `window.lemmaDesktop`.
 */
export interface DesktopBridge {
    /** Loopback HTTP base URL (`http://127.0.0.1:<port>`) of the engine. */
    readonly baseUrl: string;
    /** Per-launch 256-bit Bearer credential required by the loopback server. */
    readonly token: string;
    /** Height in CSS pixels of the titlebar overlay the page lays out under. */
    readonly titlebarHeight: number;
    setTitleBar(state: TitleBarState): void;
    toggleMaximize(): void;
    /**
     * Shows the native directory picker; resolves the chosen absolute path, or
     * `null` when canceled.
     */
    pickDirectory(): Promise<string | null>;
}
