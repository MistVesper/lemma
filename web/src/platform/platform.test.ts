import { afterEach, expect, it, vi } from "vitest";

import { ENGINE_PORT_MESSAGE } from "../../../desktop/src/titlebar";
import type { DesktopBridge } from "../../../desktop/src/titlebar";

const loadPlatform = () => {
    vi.resetModules();
    return import("./platform");
};

const bridge = (patch: Partial<DesktopBridge>): DesktopBridge => ({
    titlebarHeight: 40,
    connectEngine: () => {},
    setTitleBar: () => {},
    toggleMaximize: () => {},
    pickDirectory: () => Promise.resolve("C:\\work\\project"),
    ...patch,
});

const postPort = (
    port: MessagePort,
    source: Window | null = window,
    data = ENGINE_PORT_MESSAGE,
): void => {
    window.dispatchEvent(
        new MessageEvent("message", { source, data, ports: [port] }),
    );
};

afterEach(() => {
    delete window.lemmaDesktop;
});

it("runs as the browser client without a desktop bridge", async () => {
    const { getPlatform } = await loadPlatform();

    const platform = getPlatform();

    expect(platform.directoryPicker).toBeNull();
    expect(platform.titlebarHeight).toBe(0);
    expect(getPlatform()).toBe(platform);
});

it("reaches the desktop shell when the preload exposes its bridge", async () => {
    const setTitleBar = vi.fn<DesktopBridge["setTitleBar"]>();
    const toggleMaximize = vi.fn<DesktopBridge["toggleMaximize"]>();
    window.lemmaDesktop = bridge({ setTitleBar, toggleMaximize });
    const { getPlatform } = await loadPlatform();

    const platform = getPlatform();

    expect(platform.titlebarHeight).toBe(40);
    platform.window.setTitleBar({ theme: "dark", surface: "background" });
    platform.window.toggleMaximize();
    expect(setTitleBar).toHaveBeenCalledWith({
        theme: "dark",
        surface: "background",
    });
    expect(toggleMaximize).toHaveBeenCalledOnce();
    await expect(platform.directoryPicker?.pick()).resolves.toBe(
        "C:\\work\\project",
    );
});

it("carries lines over the port the preload hands the page", async () => {
    const { port1: engine, port2: page } = new MessageChannel();
    window.lemmaDesktop = bridge({ connectEngine: () => postPort(page) });
    const { getPlatform } = await loadPlatform();
    const received = Promise.withResolvers<unknown>();
    engine.addEventListener("message", (event) => received.resolve(event.data));
    engine.start();
    const lines: string[] = [];
    const onClose = vi.fn<() => void>();

    const channel = await getPlatform().openChannel({
        onLine: (line) => {
            lines.push(line);
        },
        onClose,
    });
    channel.send("request");
    // oxlint-disable-next-line unicorn/require-post-message-target-origin -- a message port takes no target origin
    engine.postMessage("answer");

    expect(await received.promise).toBe("request");
    await vi.waitFor(() => {
        expect(lines).toEqual(["answer"]);
    });
    expect(onClose).not.toHaveBeenCalled();
    engine.close();
    await vi.waitFor(() => {
        expect(onClose).toHaveBeenCalledOnce();
    });
});

it("takes a port only from the preload script of its own window", async () => {
    const foreign = new MessageChannel();
    const own = new MessageChannel();
    window.lemmaDesktop = bridge({
        connectEngine: () => {
            postPort(foreign.port1, null);
            postPort(foreign.port1, window, "other");
            postPort(own.port1);
        },
    });
    const { getPlatform } = await loadPlatform();
    const received = Promise.withResolvers<unknown>();
    own.port2.addEventListener("message", (event) =>
        received.resolve(event.data),
    );
    own.port2.start();

    const channel = await getPlatform().openChannel({
        onLine: () => {},
        onClose: () => {},
    });
    channel.send("request");

    expect(await received.promise).toBe("request");
    own.port2.close();
    foreign.port2.close();
});
