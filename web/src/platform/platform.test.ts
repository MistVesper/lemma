import { afterEach, expect, it, vi } from "vitest";

import type { DesktopBridge } from "../../../desktop/src/titlebar";

const loadPlatform = () => {
    vi.resetModules();
    return import("./platform");
};

afterEach(() => {
    delete window.lemmaDesktop;
});

it("runs as the browser client without a desktop bridge", async () => {
    const { getPlatform } = await loadPlatform();

    const platform = getPlatform();

    expect(platform.baseUrl).toBe("/");
    expect(platform.token).toBeNull();
    expect(platform.directoryPicker).toBeNull();
    expect(platform.titlebarHeight).toBe(0);
    expect(getPlatform()).toBe(platform);
});

it("runs on the desktop loopback endpoint when the preload exposes its bridge", async () => {
    const setTitleBar = vi.fn<DesktopBridge["setTitleBar"]>();
    const toggleMaximize = vi.fn<DesktopBridge["toggleMaximize"]>();
    window.lemmaDesktop = {
        baseUrl: "http://127.0.0.1:51234",
        token: "bearer-secret",
        titlebarHeight: 40,
        setTitleBar,
        toggleMaximize,
        pickDirectory: () => Promise.resolve("C:\\work\\project"),
    };
    const { getPlatform } = await loadPlatform();

    const platform = getPlatform();

    expect(platform.titlebarHeight).toBe(40);
    expect(platform.baseUrl).toBe("http://127.0.0.1:51234");
    expect(platform.token).toBe("bearer-secret");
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
