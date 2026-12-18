import { expect, it } from "vitest";

import { BrowserAdapter } from "./browser";

it("talks to its own origin without desktop capabilities or bearer token", () => {
    const adapter = new BrowserAdapter();

    expect(adapter.baseUrl).toBe("/");
    expect(adapter.token).toBeNull();
    expect(adapter.directoryPicker).toBeNull();
    expect(adapter.titlebarHeight).toBe(0);
    adapter.window.setTitleBar({ theme: "light", surface: "sidebar" });
    adapter.window.toggleMaximize();
});
