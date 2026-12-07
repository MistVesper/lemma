import { LAMBDA_VERTICES, MESH_ORBS } from "./brand-geometry.ts";
import type { BrandColors } from "./brand-geometry.ts";

interface Rgb {
    r: number;
    g: number;
    b: number;
}

interface ResolvedOrb {
    cx: number;
    cy: number;
    r: number;
    sigma: number;
    opacity: number;
    rgb: Rgb;
}

const SUBSAMPLES = [-0.375, -0.125, 0.125, 0.375] as const;

/**
 * Renders an anti-aliased RGBA icon buffer (`size x size`) for a porcelain
 * squircle tile.
 */
export function renderTileRgba(size: number, colors: BrandColors): Uint8Array {
    const out = new Uint8Array(size * size * 4);
    const white = parseHex(colors.white);
    const tileBot = parseHex(colors.tileBottom);
    const borderRgb = parseHex(colors.tileBorder);
    const baseBlue = parseHex(colors.blue600);
    const orbs: ResolvedOrb[] = MESH_ORBS.map((o) => ({
        cx: o.cx,
        cy: o.cy,
        r: o.r,
        sigma: o.sigma,
        opacity: o.opacity,
        rgb: parseHex(o.color(colors)),
    }));

    const scaleTo180 = 180 / size;
    const pad = size <= 24 ? 6 : 15;
    const half = (180 - pad * 2) / 2;
    const rx = half * 0.225;
    const strokeWidth = Math.max(1.2, scaleTo180 * 1);
    const aaEdge = scaleTo180 * 1.6;
    const markOffset = 27;
    const markScale = 0.7;

    for (let py = 0; py < size; py++) {
        for (let px = 0; px < size; px++) {
            const cx = (px + 0.5) * scaleTo180;
            const cy = (py + 0.5) * scaleTo180;
            const dTile = sdTile(cx - 90, cy - 90, half, rx);
            const mx = (cx - markOffset) / markScale;
            const my = (cy - markOffset) / markScale;
            const dMark = sdPolygon(mx, my, LAMBDA_VERTICES) * markScale;

            const needSuper =
                Math.abs(dTile) < aaEdge + strokeWidth ||
                Math.abs(dMark) < aaEdge;

            let rAcc = 0;
            let gAcc = 0;
            let bAcc = 0;
            let aAcc = 0;
            const samples = needSuper ? SUBSAMPLES : [0];
            const invCount = 1 / (samples.length * samples.length);

            for (const sy of samples) {
                for (const sx of samples) {
                    const ux = (px + 0.5 + sx) * scaleTo180;
                    const uy = (py + 0.5 + sy) * scaleTo180;
                    const rgba = sampleIconPoint(
                        ux,
                        uy,
                        half,
                        rx,
                        strokeWidth,
                        scaleTo180,
                        white,
                        tileBot,
                        borderRgb,
                        baseBlue,
                        orbs,
                    );
                    rAcc += rgba.r * rgba.a;
                    gAcc += rgba.g * rgba.a;
                    bAcc += rgba.b * rgba.a;
                    aAcc += rgba.a;
                }
            }

            const alpha = aAcc * invCount;
            const idx = (py * size + px) * 4;
            if (alpha > 1e-4) {
                const invA = invCount / alpha;
                out[idx] = Math.round(clamp01(rAcc * invA) * 255);
                out[idx + 1] = Math.round(clamp01(gAcc * invA) * 255);
                out[idx + 2] = Math.round(clamp01(bAcc * invA) * 255);
                out[idx + 3] = Math.round(clamp01(alpha) * 255);
            }
        }
    }
    return out;
}

function sampleIconPoint(
    ux: number,
    uy: number,
    half: number,
    rx: number,
    strokeWidth: number,
    aaWidth: number,
    white: Rgb,
    tileBot: Rgb,
    borderRgb: Rgb,
    baseBlue: Rgb,
    orbs: readonly ResolvedOrb[],
): { r: number; g: number; b: number; a: number } {
    const dShadow = sdTile(ux - 90, uy - 92.2, half, rx);
    const shadowDist = Math.max(0, dShadow);
    const shadowAlpha =
        half >= 80 ? 0 : 0.09 * Math.exp(-(shadowDist * shadowDist) / 22);

    const dTile = sdTile(ux - 90, uy - 90, half, rx);
    const tileCov = clamp01(0.5 - dTile / aaWidth);

    let r = 0;
    let g = 0;
    let b = 0;
    let a = shadowAlpha * (1 - tileCov);

    if (tileCov > 0) {
        const tGrad = clamp01((uy - (90 - half)) / (half * 2));
        let tr = white.r + (tileBot.r - white.r) * tGrad;
        let tg = white.g + (tileBot.g - white.g) * tGrad;
        let tb = white.b + (tileBot.b - white.b) * tGrad;

        const borderMix = clamp01(0.5 + (dTile + strokeWidth) / aaWidth) * 0.55;
        tr += (borderRgb.r - tr) * borderMix;
        tg += (borderRgb.g - tg) * borderMix;
        tb += (borderRgb.b - tb) * borderMix;

        const mx = (ux - 27) / 0.7;
        const my = (uy - 27) / 0.7;
        const dMark = sdPolygon(mx, my, LAMBDA_VERTICES) * 0.7;
        const markCov = clamp01(0.5 - dMark / aaWidth);

        if (markCov > 0) {
            let mr = baseBlue.r;
            let mg = baseBlue.g;
            let mb = baseBlue.b;
            for (const orb of orbs) {
                const dist = Math.hypot(mx - orb.cx, my - orb.cy);
                const w =
                    blurredDiskAlpha(dist, orb.r, orb.sigma) * orb.opacity;
                mr += (orb.rgb.r - mr) * w;
                mg += (orb.rgb.g - mg) * w;
                mb += (orb.rgb.b - mb) * w;
            }
            tr += (mr - tr) * markCov;
            tg += (mg - tg) * markCov;
            tb += (mb - tb) * markCov;
        }

        const outA = tileCov + a;
        r = (tr * tileCov) / outA;
        g = (tg * tileCov) / outA;
        b = (tb * tileCov) / outA;
        a = outA;
    }
    return { r, g, b, a };
}

function blurredDiskAlpha(dist: number, radius: number, sigma: number): number {
    const rEff = Math.max(
        radius * 0.75,
        radius - (sigma * sigma) / (2.4 * radius),
    );
    const z = (dist - rEff) / (Math.SQRT2 * sigma);
    return 0.5 * (1 - erf(z));
}

function erf(x: number): number {
    const sign = x < 0 ? -1 : 1;
    const ax = Math.abs(x);
    const t = 1 / (1 + 0.3275911 * ax);
    const poly =
        ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t -
            0.284496736) *
            t +
            0.254829592) *
        t;
    return sign * (1 - poly * Math.exp(-ax * ax));
}

function sdTile(px: number, py: number, half: number, r: number): number {
    const qx = Math.abs(px) - (half - r);
    const qy = Math.abs(py) - (half - r);
    return (
        Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) +
        Math.min(Math.max(qx, qy), 0) -
        r
    );
}

function sdPolygon(
    px: number,
    py: number,
    verts: readonly (readonly [number, number])[],
): number {
    let minDistSq = Infinity;
    let inside = false;
    for (let i = 0, j = verts.length - 1; i < verts.length; j = i++) {
        const vi = verts[i];
        const vj = verts[j];
        if (vi === undefined || vj === undefined) {
            continue;
        }
        const [xi, yi] = vi;
        const [xj, yj] = vj;
        const ex = xj - xi;
        const ey = yj - yi;
        const wx = px - xi;
        const wy = py - yi;
        const t = clamp01((wx * ex + wy * ey) / (ex * ex + ey * ey));
        const dx = wx - ex * t;
        const dy = wy - ey * t;
        const dSq = dx * dx + dy * dy;
        if (dSq < minDistSq) {
            minDistSq = dSq;
        }
        if (
            yi > py !== yj > py &&
            px < ((xj - xi) * (py - yi)) / (yj - yi) + xi
        ) {
            inside = !inside;
        }
    }
    return (inside ? -1 : 1) * Math.sqrt(minDistSq);
}

function parseHex(hex: string): Rgb {
    return {
        r: Number.parseInt(hex.slice(1, 3), 16) / 255,
        g: Number.parseInt(hex.slice(3, 5), 16) / 255,
        b: Number.parseInt(hex.slice(5, 7), 16) / 255,
    };
}

function clamp01(v: number): number {
    return Math.min(1, Math.max(0, v));
}
