import { WORDMARK_GLYPHS } from "./brand-geometry.ts";
import type { BrandColors } from "./brand-geometry.ts";
import { buildDraftingLayout } from "./hero-banner.ts";
import type { DraftingLayout, DraftingPalette } from "./hero-banner.ts";
import { parseSvgPathToContours } from "./svg-path.ts";
import type { GlyphShape } from "./svg-path.ts";
import {
    SUBSAMPLES,
    blendOver,
    clamp01,
    compositeMeshLambda,
    distToLine,
    lerpRgb,
    parseHex,
    resolveOrbs,
    sdGlyph,
    sdRoundBox,
} from "./vector-raster.ts";
import type { Rgb } from "./vector-raster.ts";

interface ParsedPalette {
    outerBg: Rgb;
    innerBg: Rgb;
    gridMinor: Rgb;
    frameBorder: Rgb;
    datumLine: Rgb;
    rayLine: Rgb;
    tickColor: Rgb;
    wordmark: Rgb;
    accentBlue: Rgb;
    accentRose: Rgb;
}

const INV_SQRT5 = 1 / Math.sqrt(5);
const WORDMARK_SHAPES: readonly GlyphShape[] = WORDMARK_GLYPHS.map(({ x, d }) =>
    parseSvgPathToContours(d, x, 0, 20),
);

/**
 * Renders the matte-charcoal architectural drafting social preview (`width x
 * height` RGBA) matching the hero banner geometry without outer glow.
 */
export function renderSocialPreviewRgba(
    width: number,
    height: number,
    colors: BrandColors,
    palette: DraftingPalette,
): Uint8Array {
    const out = new Uint8Array(width * height * 4);
    const baseBlue = parseHex(colors.blue600);
    const orbs = resolveOrbs(colors);
    const pal = parsePalette(palette);
    const scale = Math.min(width / 1280, height / 640);
    const layout = buildDraftingLayout(width, height, scale * 1.92, 36 * scale);
    const wmPad = 3 / layout.lockupScale;
    const aaEdge = 1.6;

    for (let py = 0; py < height; py++) {
        for (let px = 0; px < width; px++) {
            const cx = px + 0.5;
            const cy = py + 0.5;
            let col = sampleBackdrop(cx, cy, layout, scale, pal);
            col = compositeMeshLambda(
                col,
                px,
                py,
                layout.markOx,
                layout.markOy,
                layout.markScale,
                aaEdge,
                baseBlue,
                orbs,
            );
            col = compositeWordmark(
                col,
                px,
                py,
                layout,
                wmPad,
                aaEdge,
                pal.wordmark,
            );

            const idx = (py * width + px) * 4;
            out[idx] = Math.round(clamp01(col.r) * 255);
            out[idx + 1] = Math.round(clamp01(col.g) * 255);
            out[idx + 2] = Math.round(clamp01(col.b) * 255);
            out[idx + 3] = 255;
        }
    }
    return out;
}

function parsePalette(palette: DraftingPalette): ParsedPalette {
    return {
        outerBg: parseHex(palette.outerBg),
        innerBg: parseHex(palette.innerBg),
        gridMinor: parseHex(palette.gridMinor),
        frameBorder: parseHex(palette.frameBorder),
        datumLine: parseHex(palette.datumLine),
        rayLine: parseHex(palette.rayLine),
        tickColor: parseHex(palette.tickColor),
        wordmark: parseHex(palette.wordmark),
        accentBlue: parseHex(palette.accentBlue),
        accentRose: parseHex(palette.accentRose),
    };
}

function sampleBackdrop(
    cx: number,
    cy: number,
    layout: DraftingLayout,
    scale: number,
    pal: ParsedPalette,
): Rgb {
    const dFrame = sdRoundBox(
        cx - layout.width / 2,
        cy - layout.height / 2,
        layout.frameW / 2,
        layout.frameH / 2,
        14 * scale,
    );
    const insideFrame = clamp01(0.5 - dFrame);
    let col = blendOver(pal.outerBg, pal.innerBg, insideFrame);

    if (insideFrame > 0) {
        const pitch = 48 * scale;
        const gx = Math.abs(((cx - layout.width / 2) % pitch) + pitch) % pitch;
        const gy = Math.abs(((cy - layout.height / 2) % pitch) + pitch) % pitch;
        if (
            Math.min(gx, pitch - gx) < 0.55 ||
            Math.min(gy, pitch - gy) < 0.55
        ) {
            col = blendOver(col, pal.gridMinor, 0.72 * insideFrame);
        }

        const distX = Math.abs(cx - layout.width / 2);
        const hFade = clamp01(
            1 - Math.max(0, distX - 430 * scale) / (140 * scale),
        );
        const dH = Math.min(
            Math.abs(cy - layout.capY),
            Math.abs(cy - layout.baseY),
        );
        const dXh = Math.abs(cy - layout.xHeightY);
        if (dH < 0.85) {
            col = blendOver(
                col,
                pal.datumLine,
                (0.85 - dH) * 0.85 * hFade * insideFrame,
            );
        } else if (
            dXh < 0.75 &&
            cx >= layout.wmOx - 24 * scale &&
            cx <= layout.wmRightX + 24 * scale &&
            ((Math.floor(cx) % 10) + 10) % 10 < 4
        ) {
            col = blendOver(
                col,
                pal.datumLine,
                (0.75 - dXh) * 0.45 * insideFrame,
            );
        }

        const rayDist = Math.hypot(
            cx - layout.markCenterX,
            cy - layout.markCenterY,
        );
        const rayFade = clamp01(
            1 - Math.max(0, rayDist - 110 * scale) / (220 * scale),
        );
        if (rayFade > 0) {
            const dRay = Math.min(
                distToLine(
                    cx,
                    cy,
                    layout.topRightX,
                    layout.topRightY,
                    2 * INV_SQRT5,
                    -INV_SQRT5,
                ),
                distToLine(
                    cx,
                    cy,
                    layout.midLeftX,
                    layout.midLeftY,
                    2 * INV_SQRT5,
                    INV_SQRT5,
                ),
            );
            if (dRay < 0.9) {
                col = blendOver(
                    col,
                    pal.rayLine,
                    (0.9 - dRay) * 0.9 * rayFade * insideFrame,
                );
            }
        }

        const vFade = clamp01(
            1 - Math.abs(cy - layout.height / 2) / (230 * scale),
        );
        const dV = Math.min(
            Math.abs(cx - layout.wmOx),
            Math.abs(cx - layout.botLeftX),
            Math.abs(cx - layout.botRightX),
        );
        if (dV < 0.75 && vFade > 0) {
            col = blendOver(
                col,
                pal.datumLine,
                (0.75 - dV) * 0.55 * vFade * insideFrame,
            );
        }

        const tickLen = 6.5 * scale;
        for (const [tx, ty] of layout.crosshairs) {
            const dx = Math.abs(cx - tx);
            const dy = Math.abs(cy - ty);
            if ((dx < tickLen && dy < 0.85) || (dy < tickLen && dx < 0.85)) {
                col = blendOver(col, pal.tickColor, 0.85 * insideFrame);
            }
        }

        const barY = layout.baseY + 56 * scale;
        if (
            cx >= layout.botLeftX &&
            cx <= layout.wmRightX &&
            Math.abs(cy - barY) < 1.25
        ) {
            const tBar =
                (cx - layout.botLeftX) / (layout.wmRightX - layout.botLeftX);
            const barCol =
                tBar < 0.22
                    ? lerpRgb(pal.accentRose, pal.accentBlue, tBar / 0.22)
                    : pal.frameBorder;
            col = blendOver(
                col,
                barCol,
                (tBar < 0.22 ? 0.9 : 0.7) * insideFrame,
            );
        }
    }

    const borderCov = clamp01(1 - Math.abs(dFrame + 0.5));
    return borderCov > 0 ? blendOver(col, pal.frameBorder, borderCov) : col;
}

function compositeWordmark(
    bg: Rgb,
    px: number,
    py: number,
    layout: DraftingLayout,
    wmPad: number,
    aaEdge: number,
    wordmarkColor: Rgb,
): Rgb {
    const wx0 = (px + 0.5 - layout.wmOx) / layout.lockupScale;
    const wy0 = (py + 0.5 - layout.originY) / layout.lockupScale;
    if (wx0 < -2 || wx0 > 338 || wy0 < 12 || wy0 > 94) {
        return bg;
    }
    const dWm0 = sdWordmark(wx0, wy0, wmPad) * layout.lockupScale;
    if (dWm0 >= aaEdge) {
        return bg;
    }
    const samples = Math.abs(dWm0) < aaEdge ? SUBSAMPLES : [0];
    const invN = 1 / (samples.length * samples.length);
    let covAcc = 0;
    for (const sy of samples) {
        for (const sx of samples) {
            const wx = (px + 0.5 + sx - layout.wmOx) / layout.lockupScale;
            const wy = (py + 0.5 + sy - layout.originY) / layout.lockupScale;
            covAcc += clamp01(
                0.5 - sdWordmark(wx, wy, wmPad) * layout.lockupScale,
            );
        }
    }
    return blendOver(bg, wordmarkColor, covAcc * invN);
}

function sdWordmark(wx: number, wy: number, pad: number): number {
    let best = Infinity;
    for (const glyph of WORDMARK_SHAPES) {
        if (
            wx < glyph.minX - pad ||
            wx > glyph.maxX + pad ||
            wy < glyph.minY - pad ||
            wy > glyph.maxY + pad
        ) {
            continue;
        }
        const dist = sdGlyph(wx, wy, glyph);
        if (dist < best) {
            best = dist;
        }
    }
    return best;
}
