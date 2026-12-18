import type { PlatformAdapter, WindowCapabilities } from "./types";

function ignoreWindowCommand(): void {}

export class BrowserAdapter implements PlatformAdapter {
    readonly baseUrl = "/";
    readonly token = null;
    readonly directoryPicker = null;

    readonly window: WindowCapabilities = {
        setTitleBar: ignoreWindowCommand,
        toggleMaximize: ignoreWindowCommand,
    };

    readonly titlebarHeight = 0;
}
