/** Height in CSS pixels of the window's titlebar overlay. */
export const TITLEBAR_HEIGHT = 40;

/** Color theme of the page under the window's titlebar overlay. */
export type PageTheme = "light" | "dark";

/**
 * Look of the window's titlebar overlay: the theme of the page, dimmed while
 * the scrim of a modal covers the page.
 */
export type TitleBarTheme = PageTheme | `${PageTheme}-dimmed`;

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
}
