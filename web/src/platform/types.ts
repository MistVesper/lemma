import type { TitleBarState } from "../../../desktop/src/titlebar";

export interface WindowCapabilities {
    setTitleBar(state: TitleBarState): void;
    toggleMaximize(): void;
}

export interface DirectoryPicker {
    pick(): Promise<string | null>;
}

export interface PlatformAdapter {
    readonly baseUrl: string;
    readonly token: string | null;
    readonly window: WindowCapabilities;
    /** Native directory picker; `null` in the browser. */
    readonly directoryPicker: DirectoryPicker | null;
    readonly titlebarHeight: number;
}
