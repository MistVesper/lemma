import type {
    DesktopBridge,
    TitleBarState,
} from "../../../desktop/src/titlebar";
import type { DirectoryPicker, PlatformAdapter } from "./types";

declare global {
    interface Window {
        lemmaDesktop?: DesktopBridge;
    }
}

export class DesktopAdapter implements PlatformAdapter {
    readonly baseUrl: string;
    readonly token: string;
    readonly window: PlatformAdapter["window"];
    readonly directoryPicker: DirectoryPicker;
    readonly titlebarHeight: number;

    constructor(bridge: DesktopBridge) {
        this.baseUrl = bridge.baseUrl;
        this.token = bridge.token;
        this.titlebarHeight = bridge.titlebarHeight;
        this.window = {
            setTitleBar: (state: TitleBarState): void => {
                bridge.setTitleBar(state);
            },
            toggleMaximize: (): void => {
                bridge.toggleMaximize();
            },
        };
        this.directoryPicker = { pick: () => bridge.pickDirectory() };
    }
}
