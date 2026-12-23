import { contextBridge, ipcRenderer } from "electron";

import { APP_ORIGIN } from "./app-origin";
import { ENGINE_PORT_MESSAGE, TITLEBAR_HEIGHT } from "./titlebar";
import type { DesktopBridge, TitleBarTheme } from "./titlebar";

ipcRenderer.on("engine-port", (event) => {
    window.postMessage(ENGINE_PORT_MESSAGE, APP_ORIGIN, event.ports);
});

const bridge: DesktopBridge = {
    titlebarHeight: TITLEBAR_HEIGHT,
    connectEngine: (): void => {
        ipcRenderer.send("connect-engine");
    },
    setTitleBar: (theme: TitleBarTheme): void => {
        ipcRenderer.send("set-titlebar", theme);
    },
    toggleMaximize: (): void => {
        ipcRenderer.send("toggle-maximize");
    },
    pickDirectory: async (): Promise<string | null> => {
        const chosen: unknown = await ipcRenderer.invoke("pick-directory");
        return typeof chosen === "string" ? chosen : null;
    },
};
contextBridge.exposeInMainWorld("lemmaDesktop", bridge);
