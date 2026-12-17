import fs from "node:fs";
import path from "node:path";

import { ROOT_DIR } from "../shared/repository.ts";
import {
    BRAND_COLORS,
    DARK_BRAND_COLORS,
    renderAndroidBackgroundXml,
    renderAndroidForegroundXml,
    renderAndroidMonochromeXml,
    renderMarkSvg,
    renderMonoMarkSvg,
} from "./brand-geometry.ts";
import type { BrandColors } from "./brand-geometry.ts";
import { DARK_DRAFTING_PALETTE, renderHeroBannerSvg } from "./hero-banner.ts";
import { encodeIcns, encodeIco, encodePng } from "./icon-containers.ts";
import { renderSocialPreviewRgba } from "./raster-banner.ts";
import { renderAvatarRgba, renderTileRgba } from "./raster-icon.ts";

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
    utf8(
        "design/hero-banner.svg",
        renderHeroBannerSvg(DARK_BRAND_COLORS, DARK_DRAFTING_PALETTE),
    );
    files.set(
        "design/avatar.png",
        encodePng(512, 512, renderAvatarRgba(512, colors)),
    );
    files.set(
        "design/social-preview.png",
        encodePng(
            1280,
            640,
            renderSocialPreviewRgba(
                1280,
                640,
                DARK_BRAND_COLORS,
                DARK_DRAFTING_PALETTE,
            ),
        ),
    );
    utf8("web/public/favicon.svg", markSvg);

    const resBase = "mobile/androidApp/src/main/res";
    utf8(
        `${resBase}/drawable/ic_launcher_background.xml`,
        renderAndroidBackgroundXml(colors),
    );
    utf8(
        `${resBase}/drawable/ic_launcher_foreground.xml`,
        renderAndroidForegroundXml(colors),
    );
    utf8(
        `${resBase}/drawable/ic_launcher_monochrome.xml`,
        renderAndroidMonochromeXml(),
    );

    const squircleCache = new Map<number, Buffer>();
    const getSquirclePng = (size: number): Buffer => {
        const cached = squircleCache.get(size);
        if (cached !== undefined) {
            return cached;
        }
        const png = encodePng(size, size, renderTileRgba(size, colors));
        squircleCache.set(size, png);
        return png;
    };

    files.set("desktop/icons/icon.png", getSquirclePng(512));
    files.set(
        "desktop/icons/icon.ico",
        encodeIco(
            ICO_SIZES.map((size) => ({ size, png: getSquirclePng(size) })),
        ),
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
    return files;
}

function main(): void {
    const checkOnly = process.argv.includes("--check");
    const targets = buildAllTargets(BRAND_COLORS);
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
