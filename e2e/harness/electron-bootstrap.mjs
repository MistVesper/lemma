import { createRequire, Module } from "node:module";
import path from "node:path";
import { pathToFileURL } from "node:url";
import electron from "electron";

const MAIN = path.join(
    import.meta.dirname,
    "../../desktop/.vite/build/main.cjs",
);

electron.app.on("session-created", (session) => {
    session.setSpellCheckerEnabled(false);
    session.setSpellCheckerLanguages([]);
});

if (process.platform === "win32") {
    placeWindowsOffScreen();
}

await import(pathToFileURL(MAIN).href);

/**
 * Makes `require("electron")` return a `BrowserWindow` that opens outside every
 * display without taking the focus. Windows slows the animation frames of
 * hidden windows to 1 Hz, so the windows are shown.
 */
function placeWindowsOffScreen() {
    const BrowserWindow = new Proxy(electron.BrowserWindow, {
        construct: (target, args) => {
            /** @type {unknown} */
            const options = args[0];
            const window = new target(
                Object.assign({}, options, {
                    x: -32_000,
                    y: -32_000,
                    show: false,
                }),
            );
            window.showInactive();
            return window;
        },
    });
    const replacement = new Module("electron");
    replacement.loaded = true;
    replacement.exports = Object.defineProperties(
        {},
        {
            ...Object.getOwnPropertyDescriptors(electron),
            BrowserWindow: { value: BrowserWindow, enumerable: true },
        },
    );
    createRequire(import.meta.url).cache.electron = replacement;
}
