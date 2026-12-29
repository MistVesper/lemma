import { LAMBDA_VERTICES, MESH_ORBS } from "./brand-geometry.ts";
import type { BrandColors } from "./brand-geometry.ts";
import type { Contour, GlyphShape } from "./svg-path.ts";

export interface Rgb {
    r: number;
    g: number;
    b: number;
}

export interface ResolvedOrb {
    cx: number;
    cy: number;
    r: number;
    sigma: number;
    opacity: number;
    rgb: Rgb;
}

export const SUBSAMPLES = [-0.375, -0.125, 0.125, 0.375] as const;

export function parseHex(hex: string): Rgb {
    return {
        r: Number.parseInt(hex.slice(1, 3), 16) / 255,
        g: Number.parseInt(hex.slice(3, 5), 16) / 255,
        b: Number.parseInt(hex.slice(5, 7), 16) / 255,
    };
}

export function clamp01(value: number): number {
    return Math.min(1, Math.max(0, value));
}

export function writeOpaqueRgb(
    out: Uint8Array,
    offset: number,
    col: Rgb,
): void {
    out[offset] = Math.round(clamp01(col.r) * 255);
    out[offset + 1] = Math.round(clamp01(col.g) * 255);
    out[offset + 2] = Math.round(clamp01(col.b) * 255);
    out[offset + 3] = 255;
}

export function lerpRgb(a: Rgb, b: Rgb, t: number): Rgb {
    return {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
    };
}

export function blendOver(base: Rgb, fg: Rgb, alpha: number): Rgb {
    return {
        r: base.r + (fg.r - base.r) * alpha,
        g: base.g + (fg.g - base.g) * alpha,
        b: base.b + (fg.b - base.b) * alpha,
    };
}

export function resolveOrbs(colors: BrandColors): ResolvedOrb[] {
    return MESH_ORBS.map((orb) => ({
        cx: orb.cx,
        cy: orb.cy,
        r: orb.r,
        sigma: orb.sigma,
        opacity: orb.opacity,
        rgb: parseHex(orb.color(colors)),
    }));
}

export function sampleMeshColor(
    mx: number,
    my: number,
    baseBlue: Rgb,
    orbs: readonly ResolvedOrb[],
): Rgb {
    let r = baseBlue.r;
    let g = baseBlue.g;
    let b = baseBlue.b;
    for (const orb of orbs) {
        const dist = Math.hypot(mx - orb.cx, my - orb.cy);
        const weight = blurredDiskAlpha(dist, orb.r, orb.sigma) * orb.opacity;
        r += (orb.rgb.r - r) * weight;
        g += (orb.rgb.g - g) * weight;
        b += (orb.rgb.b - b) * weight;
    }
    return { r, g, b };
}

export function sdRoundBox(
    px: number,
    py: number,
    halfW: number,
    halfH: number,
    radius: number,
): number {
    const qx = Math.abs(px) - (halfW - radius);
    const qy = Math.abs(py) - (halfH - radius);
    return (
        Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) +
        Math.min(Math.max(qx, qy), 0) -
        radius
    );
}

export function distToLine(
    x: number,
    y: number,
    x0: number,
    y0: number,
    nx: number,
    ny: number,
): number {
    return Math.abs((x - x0) * nx + (y - y0) * ny);
}

export function sdPolygon(px: number, py: number, verts: Contour): number {
    return sdContours(px, py, [verts]);
}

export function sdGlyph(px: number, py: number, glyph: GlyphShape): number {
    return sdContours(px, py, glyph.contours);
}

/** Composites the anti-aliased mesh lambda over `bg` at pixel `(px, py)`. */
export function compositeMeshLambda(
    bg: Rgb,
    px: number,
    py: number,
    markOx: number,
    markOy: number,
    markScale: number,
    aaEdge: number,
    baseBlue: Rgb,
    orbs: readonly ResolvedOrb[],
): Rgb {
    const mx0 = (px + 0.5 - markOx) / markScale;
    const my0 = (py + 0.5 - markOy) / markScale;
    if (mx0 < 28 || mx0 > 154 || my0 < 24 || my0 > 156) {
        return bg;
    }
    const dMark0 = sdPolygon(mx0, my0, LAMBDA_VERTICES) * markScale;
    if (dMark0 >= aaEdge) {
        return bg;
    }
    const samples = Math.abs(dMark0) < aaEdge ? SUBSAMPLES : [0];
    const invN = 1 / (samples.length * samples.length);
    let rAcc = 0;
    let gAcc = 0;
    let bAcc = 0;
    for (const sy of samples) {
        for (const sx of samples) {
            const mx = (px + 0.5 + sx - markOx) / markScale;
            const my = (py + 0.5 + sy - markOy) / markScale;
            const cov = clamp01(
                0.5 - sdPolygon(mx, my, LAMBDA_VERTICES) * markScale,
            );
            const sampled =
                cov > 0
                    ? blendOver(
                          bg,
                          sampleMeshColor(mx, my, baseBlue, orbs),
                          cov,
                      )
                    : bg;
            rAcc += sampled.r;
            gAcc += sampled.g;
            bAcc += sampled.b;
        }
    }
    return { r: rAcc * invN, g: gAcc * invN, b: bAcc * invN };
}

function sdContours(
    px: number,
    py: number,
    contours: readonly Contour[],
): number {
    let minDistSq = Infinity;
    let inside = false;
    for (const verts of contours) {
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
            const denom = ex * ex + ey * ey;
            const t = denom > 0 ? clamp01((wx * ex + wy * ey) / denom) : 0;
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
    }
    return (inside ? -1 : 1) * Math.sqrt(minDistSq);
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
