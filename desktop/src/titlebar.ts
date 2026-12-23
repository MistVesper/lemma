/** Height in CSS pixels of the window's titlebar overlay. */
export const TITLEBAR_HEIGHT = 40;

/** Theme that the window's titlebar overlay follows. */
export type TitleBarTheme = "light" | "dark";

/**
 * Data of the window message that hands the page the engine port it asked for
 * with {@link DesktopBridge.connectEngine}.
 */
export const ENGINE_PORT_MESSAGE = "lemma-engine-port";

/**
 * The API the desktop preload exposes to the web client as
 * `window.lemmaDesktop`.
 */
export interface DesktopBridge {
    /** Height in CSS pixels of the titlebar overlay the page lays out under. */
    readonly titlebarHeight: number;
    /**
     * Opens a connection to the engine. Its port arrives in an
     * {@link ENGINE_PORT_MESSAGE} window message, because the context bridge
     * cannot return one, and carries one JSON line per message.
     */
    connectEngine(): void;
    setTitleBar(theme: TitleBarTheme): void;
    toggleMaximize(): void;
    /**
     * Shows the native directory picker; resolves the chosen absolute path, or
     * `null` when canceled.
     */
    pickDirectory(): Promise<string | null>;
}
