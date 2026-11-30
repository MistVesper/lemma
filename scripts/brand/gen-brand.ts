import fs from "node:fs";
import path from "node:path";
import { ROOT_DIR } from "../shared/repository.ts";
import {
    readBrandColors,
    renderAndroidBackgroundXml,
    renderAndroidForegroundXml,
    renderAndroidMonochromeXml,
    renderHeroBannerSvg,
    renderMarkSvg,
    renderMonoMarkSvg,
    type BrandColors,
} from "./brand-geometry.ts";
import {
    encodeIcns,
    encodeIco,
    encodePng,
} from "./icon-containers.ts";
import { renderTileRgba } from "./raster-icon.ts";

const TOKENS_PATH = path.join(ROOT_DIR, "design/tokens.json");

const ANDROID_DENSITIES: readonly { dir: string; size: number }[] = [
    { dir: "mipmap-mdpi", size: 48 },
    { dir: "mipmap-hdpi", size: 72 },
    { dir: "mipmap-xhdpi", size: 96 },
    { dir: "mipmap-xxhdpi", size: 144 },
    { dir: "mipmap-xxxhdpi", size: 192 },
];

const ICO_SIZES = [16, 24, 32, 48, 256] as const;

const ICNS_ENTRIES: readonly { type: string; size: number }[] = [
    { type: "icp4", size: 16 },
    { type: "icp5", size: 32 },
    { type: "icp6", size: 64 },
    { type: "ic07", size: 128 },
    { type: "ic08", size: 256 },
    { type: "ic09", size: 512 },
    { type: "ic10", size: 1024 },
];

function buildAllTargets(colors: BrandColors): Map<string, Buffer> {
    const files = new Map<string, Buffer>();
    const utf8 = (rel: string, text: string) =>
        files.set(rel, Buffer.from(text, "utf8"));

    const markSvg = renderMarkSvg(colors);
    utf8("design/logo-mark.svg", markSvg);
    utf8("design/logo-mark-mono.svg", renderMonoMarkSvg());
    utf8("design/hero-banner.svg", renderHeroBannerSvg(colors));
    utf8("web/public/favicon.svg", markSvg);

    const resBase = "mobile/androidApp/src/main/res";
    utf8(`${resBase}/drawable/ic_launcher_background.xml`, renderAndroidBackgroundXml(colors));
    utf8(`${resBase}/drawable/ic_launcher_foreground.xml`, renderAndroidForegroundXml(colors));
    utf8(`${resBase}/drawable/ic_launcher_monochrome.xml`, renderAndroidMonochromeXml());

    const squircleCache = new Map<number, Buffer>();
    const getSquirclePng = (size: number): Buffer => {
        const cached = squircleCache.get(size);
        if (cached !== undefined) return cached;
        const png = encodePng(size, size, renderTileRgba(size, colors, "squircle"));
        squircleCache.set(size, png);
        return png;
    };

    files.set("desktop/icons/icon.png", getSquirclePng(512));
    files.set(
        "desktop/icons/icon.ico",
        encodeIco(ICO_SIZES.map((size) => ({ size, png: getSquirclePng(size) }))),
    );
    files.set(
        "desktop/icons/icon.icns",
        encodeIcns(
            ICNS_ENTRIES.map(({ type, size }) => ({
                type,
                png: getSquirclePng(size),
            })),
        ),
    );

    for (const { dir, size } of ANDROID_DENSITIES) {
        files.set(`${resBase}/${dir}/ic_launcher.png`, getSquirclePng(size));
        const roundPng = encodePng(
            size,
            size,
            renderTileRgba(size, colors, "circle"),
        );
        files.set(`${resBase}/${dir}/ic_launcher_round.png`, roundPng);
    }
    return files;
}

function main(): void {
    const checkOnly = process.argv.includes("--check");
    const colors = readBrandColors(TOKENS_PATH);
    const targets = buildAllTargets(colors);
    const stale: string[] = [];

    for (const [rel, expected] of targets) {
        const abs = path.join(ROOT_DIR, rel);
        if (checkOnly) {
            const current = fs.existsSync(abs) ? fs.readFileSync(abs) : null;
            if (current === null || !current.equals(expected)) {
                stale.push(rel);
            }
        } else {
            fs.mkdirSync(path.dirname(abs), { recursive: true });
            fs.writeFileSync(abs, expected);
            console.log(`Generated ${rel}`);
        }
    }

    if (checkOnly && stale.length > 0) {
        throw new Error(
            `Out-of-date brand assets (run 'just brand-gen'):\n  ${stale.join("\n  ")}`,
        );
    }
}

main();
