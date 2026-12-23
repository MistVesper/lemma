import { ENGINE_PORT_MESSAGE } from "../../../desktop/src/titlebar";
import type {
    DesktopBridge,
    TitleBarState,
} from "../../../desktop/src/titlebar";
import type {
    DirectoryPicker,
    EngineChannel,
    EngineChannelListener,
    PlatformAdapter,
} from "./types";

declare global {
    interface Window {
        lemmaDesktop?: DesktopBridge;
    }
}

export class DesktopAdapter implements PlatformAdapter {
    readonly window: PlatformAdapter["window"];
    readonly directoryPicker: DirectoryPicker;
    readonly titlebarHeight: number;
    readonly #bridge: DesktopBridge;

    constructor(bridge: DesktopBridge) {
        this.#bridge = bridge;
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

    /** Takes a message port to the engine process from the preload script. */
    async openChannel(listener: EngineChannelListener): Promise<EngineChannel> {
        const port = await this.#requestPort();
        port.addEventListener("message", (event: MessageEvent<string>) => {
            listener.onLine(event.data);
        });
        port.addEventListener("close", listener.onClose);
        port.start();
        return { send: (line) => port.postMessage(line) };
    }

    #requestPort(): Promise<MessagePort> {
        return new Promise((resolve) => {
            const takePort = (event: MessageEvent<unknown>) => {
                const [port] = event.ports;
                if (
                    event.source !== window ||
                    event.data !== ENGINE_PORT_MESSAGE ||
                    port === undefined
                ) {
                    return;
                }
                window.removeEventListener("message", takePort);
                resolve(port);
            };
            window.addEventListener("message", takePort);
            this.#bridge.connectEngine();
        });
    }
}
