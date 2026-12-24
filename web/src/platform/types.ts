import type { TitleBarTheme } from "../../../desktop/src/titlebar";

export interface WindowCapabilities {
    setTitleBar(theme: TitleBarTheme): void;
    toggleMaximize(): void;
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
    readonly titlebarHeight: number;
}
