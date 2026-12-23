import type { TitleBarState } from "../../../desktop/src/titlebar";

export interface WindowCapabilities {
    setTitleBar(state: TitleBarState): void;
    toggleMaximize(): void;
}

export interface DirectoryPicker {
    pick(): Promise<string | null>;
}

/** An open connection to the engine, carrying one JSON line per message. */
export interface EngineChannel {
    send(line: string): void;
}

export interface EngineChannelListener {
    onLine: (line: string) => void;
    /** The channel closed, or could not open. */
    onClose: () => void;
}

export interface PlatformAdapter {
    /**
     * Connects to the engine; resolves once the channel is open and stays
     * pending when it cannot open, which `listener.onClose` reports.
     */
    openChannel(listener: EngineChannelListener): Promise<EngineChannel>;
    readonly window: WindowCapabilities;
    /** Native directory picker; `null` in the browser. */
    readonly directoryPicker: DirectoryPicker | null;
    readonly titlebarHeight: number;
}
