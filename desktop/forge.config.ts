import path from "node:path";
import { MakerDeb } from "@electron-forge/maker-deb";
import { MakerRpm } from "@electron-forge/maker-rpm";
import { MakerSquirrel } from "@electron-forge/maker-squirrel";
import { MakerZIP } from "@electron-forge/maker-zip";
import { FusesPlugin } from "@electron-forge/plugin-fuses";
import { VitePlugin } from "@electron-forge/plugin-vite";
import type { ForgeConfig } from "@electron-forge/shared-types";
import { FuseV1Options, FuseVersion } from "@electron/fuses";

import { addonFile } from "./src/engine-addon";

const engineAddonPath = (): string =>
    path.join(__dirname, "..", "target", "release", addonFile());

const iconBase = path.join(__dirname, "icons", "icon");
const copyright = "Copyright (c) 2026-2027 wanzhao-ysy";

const config: ForgeConfig = {
    packagerConfig: {
        appCopyright: copyright,
        asar: true,
        icon: iconBase,
        extraResource: [
            engineAddonPath(),
            path.join(__dirname, "..", "LICENSE"),
        ],
        // Mirrors plugin-vite's default ignore (which only keeps .vite) and
        // additionally keeps the bundled web build and window icons.
        ignore: (file) => {
            if (file === "") {
                return false;
            }
            return (
                !file.startsWith("/.vite") &&
                !file.startsWith("/web-dist") &&
                !file.startsWith("/icons")
            );
        },
    },
    makers: [
        new MakerSquirrel({
            name: "lemma",
            setupIcon: `${iconBase}.ico`,
            copyright,
        }),
        new MakerZIP({}, ["darwin"]),
        new MakerRpm({
            options: { icon: `${iconBase}.png`, license: "MIT", copyright },
        }),
        new MakerDeb({ options: { icon: `${iconBase}.png`, copyright } }),
    ],
    plugins: [
        new VitePlugin({
            build: [
                {
                    entry: "src/main.ts",
                    config: "vite.main.config.mts",
                    target: "main",
                },
                {
                    entry: "src/preload.ts",
                    config: "vite.main.config.mts",
                    target: "preload",
                },
                {
                    entry: "src/engine-host.ts",
                    config: "vite.main.config.mts",
                    target: "main",
                },
            ],
            renderer: [],
        }),
        new FusesPlugin({
            version: FuseVersion.V1,
            [FuseV1Options.RunAsNode]: false,
            [FuseV1Options.EnableCookieEncryption]: true,
            [FuseV1Options.EnableNodeOptionsEnvironmentVariable]: false,
            [FuseV1Options.EnableNodeCliInspectArguments]: false,
            [FuseV1Options.EnableEmbeddedAsarIntegrityValidation]: true,
            [FuseV1Options.OnlyLoadAppFromAsar]: true,
        }),
    ],
};

export default config;
