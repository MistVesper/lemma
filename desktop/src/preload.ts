import { contextBridge, ipcRenderer } from "electron";

import type { EngineEndpoint } from "./engine";
import { TITLEBAR_HEIGHT } from "./titlebar";
import type { DesktopBridge, TitleBarState } from "./titlebar";

const isEndpoint = (value: unknown): value is EngineEndpoint =>
    typeof value === "object" &&
    value !== null &&
    "baseUrl" in value &&
    typeof value.baseUrl === "string" &&
    "token" in value &&
    typeof value.token === "string";

const rawEndpoint: unknown = ipcRenderer.sendSync("engine-endpoint");
const endpoint: EngineEndpoint = isEndpoint(rawEndpoint)
    ? rawEndpoint
    : { baseUrl: "http://127.0.0.1:0", token: "" };

const bridge: DesktopBridge = {
    baseUrl: endpoint.baseUrl,
    token: endpoint.token,
    titlebarHeight: TITLEBAR_HEIGHT,
    setTitleBar: (state: TitleBarState): void => {
        ipcRenderer.send("set-titlebar", state);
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
