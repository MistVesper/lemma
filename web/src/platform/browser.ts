import type {
    EngineChannel,
    EngineChannelListener,
    PlatformAdapter,
    WindowCapabilities,
} from "./types";

function ignoreWindowCommand(): void {}

export class BrowserAdapter implements PlatformAdapter {
    readonly directoryPicker = null;

    readonly window: WindowCapabilities = {
        setTitleBar: ignoreWindowCommand,
        toggleMaximize: ignoreWindowCommand,
    };

    readonly titlebarHeight = 0;

    /** Opens the `/rpc` WebSocket of the daemon that serves the page. */
    openChannel(listener: EngineChannelListener): Promise<EngineChannel> {
        const scheme = location.protocol === "https:" ? "wss" : "ws";
        const socket = new WebSocket(`${scheme}://${location.host}/rpc`);
        socket.addEventListener("message", (event: MessageEvent<string>) => {
            listener.onLine(event.data);
        });
        socket.addEventListener("close", listener.onClose);
        return new Promise((resolve) => {
            socket.addEventListener("open", () => {
                resolve({ send: (line) => socket.send(line) });
            });
        });
    }
}
