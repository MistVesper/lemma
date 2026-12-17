import {
    LAMBDA_PATH,
    WORDMARK_GLYPHS,
    WORDMARK_RIGHT_X,
} from "./brand-geometry.ts";
import type { BrandColors } from "./brand-geometry.ts";

export interface DraftingPalette {
    outerBg: string;
    innerBg: string;
    gridMinor: string;
    frameBorder: string;
    datumLine: string;
    rayLine: string;
    tickColor: string;
    wordmark: string;
    accentBlue: string;
    accentRose: string;
}

export interface DraftingLayout {
    width: number;
    height: number;
    framePad: number;
    frameW: number;
    frameH: number;
    lockupScale: number;
    originY: number;
    markScale: number;
    markOx: number;
    markOy: number;
    wmOx: number;
    capY: number;
    xHeightY: number;
    baseY: number;
    wmRightX: number;
    botLeftX: number;
    botRightX: number;
    topRightX: number;
    topRightY: number;
    midLeftX: number;
    midLeftY: number;
    markCenterX: number;
    markCenterY: number;
    crosshairs: readonly (readonly [number, number])[];
}

/** Matte warm-charcoal drafting palette aligned with design/tokens.json. */
export const DARK_DRAFTING_PALETTE: DraftingPalette = {
    outerBg: "#121211",
    innerBg: "#191918",
    gridMinor: "#232321",
    frameBorder: "#2e2e2b",
    datumLine: "#343430",
    rayLine: "#3b3b36",
    tickColor: "#595853",
    wordmark: "#eeeeec",
    accentBlue: "#7cb3f9",
    accentRose: "#e385a9",
};

/** Computes shared drafting frame, lockup, and ±2:1 ray geometry for banners. */
export function buildDraftingLayout(
    width: number,
    height: number,
    lockupScale: number,
    framePad: number,
): DraftingLayout {
    const lockupWidth = 423.56 * lockupScale;
    const lockupHeight = 73.4 * lockupScale;
    const originX = (width - lockupWidth) / 2 - 10.24 * lockupScale;
    const originY =
        (height - lockupHeight) / 2 - 16 * lockupScale - 8 * (framePad / 36);
    const markScale = 0.57 * lockupScale;
    const markOx = originX - 8 * lockupScale;
    const markOy = originY + 1.5 * lockupScale;
    const wmOx = originX + 100 * lockupScale;
    const tickInset = framePad + 28 * (framePad / 36);

    return {
        width,
        height,
        framePad,
        frameW: width - framePad * 2,
        frameH: height - framePad * 2,
        lockupScale,
        originY,
        markScale,
        markOx,
        markOy,
        wmOx,
        capY: originY + 16 * lockupScale,
        xHeightY: originY + 34.6 * lockupScale,
        baseY: originY + 88 * lockupScale,
        wmRightX: wmOx + WORDMARK_RIGHT_X * lockupScale,
        botLeftX: markOx + 32 * markScale,
        botRightX: markOx + 150 * markScale,
        topRightX: markOx + 88 * markScale,
        topRightY: markOy + 28 * markScale,
        midLeftX: markOx + 72 * markScale,
        midLeftY: markOy + 56 * markScale,
        markCenterX: markOx + 91 * markScale,
        markCenterY: markOy + 90 * markScale,
        crosshairs: [
            [tickInset, tickInset],
            [width - tickInset, tickInset],
            [tickInset, height - tickInset],
            [width - tickInset, height - tickInset],
        ],
    };
}

/**
 * Renders the `1600x580` matte-charcoal architectural drafting hero banner SVG
 * with horizontal brand lockup and exact ±2:1 geometric construction guides.
 */
export function renderHeroBannerSvg(
    colors: BrandColors,
    palette: DraftingPalette,
): string {
    const layout = buildDraftingLayout(1600, 580, 1.92, 36);
    const rayY0 = layout.framePad;
    const rayY1 = layout.height - layout.framePad;
    const rightRayX0 = layout.topRightX + (rayY0 - layout.topRightY) / 2;
    const rightRayX1 = layout.topRightX + (rayY1 - layout.topRightY) / 2;
    const leftRayX0 = layout.midLeftX - (rayY0 - layout.midLeftY) / 2;
    const leftRayX1 = layout.midLeftX - (rayY1 - layout.midLeftY) / 2;

    const hLineX0 = 230;
    const hLineX1 = 1370;
    const barY = layout.baseY + 56;
    const barSplitX =
        layout.botLeftX + (layout.wmRightX - layout.botLeftX) * 0.22;

    const crosshairPaths = layout.crosshairs
        .map(
            ([x, y]) =>
                `            <path d="M ${fmt(x - 6)} ${fmt(y)} H ${fmt(x + 6)} M ${fmt(x)} ${fmt(y - 6)} V ${fmt(y + 6)}" />`,
        )
        .join("\n");

    const wordmarkPaths = WORDMARK_GLYPHS.map(({ x, d }) =>
        x === 0
            ? `        <path d="${d}" />`
            : `        <path transform="translate(${x} 0)" d="${d}" />`,
    ).join("\n");

    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${layout.width} ${layout.height}" width="${layout.width}" height="${layout.height}">
    <defs>
        <clipPath id="frame-clip">
            <rect x="${layout.framePad}" y="${layout.framePad}" width="${layout.frameW}" height="${layout.frameH}" rx="14" />
        </clipPath>
        <pattern id="draft-grid" x="${layout.width / 2}" y="${layout.height / 2}" width="48" height="48" patternUnits="userSpaceOnUse">
            <path d="M 48 0 H 0 V 48" fill="none" stroke="${palette.gridMinor}" stroke-opacity="0.72" stroke-width="1" />
        </pattern>
        <linearGradient id="h-datum-fade" gradientUnits="userSpaceOnUse" x1="${hLineX0}" y1="0" x2="${hLineX1}" y2="0">
            <stop offset="0%" stop-color="${palette.datumLine}" stop-opacity="0" />
            <stop offset="12%" stop-color="${palette.datumLine}" stop-opacity="0.85" />
            <stop offset="88%" stop-color="${palette.datumLine}" stop-opacity="0.85" />
            <stop offset="100%" stop-color="${palette.datumLine}" stop-opacity="0" />
        </linearGradient>
        <linearGradient id="v-datum-fade" gradientUnits="userSpaceOnUse" x1="0" y1="60" x2="0" y2="520">
            <stop offset="0%" stop-color="${palette.datumLine}" stop-opacity="0" />
            <stop offset="50%" stop-color="${palette.datumLine}" stop-opacity="0.55" />
            <stop offset="100%" stop-color="${palette.datumLine}" stop-opacity="0" />
        </linearGradient>
        <radialGradient id="ray-fade" gradientUnits="userSpaceOnUse" cx="${fmt(layout.markCenterX)}" cy="${fmt(layout.markCenterY)}" r="330">
            <stop offset="0%" stop-color="#ffffff" stop-opacity="0.9" />
            <stop offset="33%" stop-color="#ffffff" stop-opacity="0.9" />
            <stop offset="100%" stop-color="#ffffff" stop-opacity="0" />
        </radialGradient>
        <mask id="ray-mask">
            <rect width="${layout.width}" height="${layout.height}" fill="url(#ray-fade)" />
        </mask>
        <linearGradient id="accent-bar" gradientUnits="userSpaceOnUse" x1="${fmt(layout.botLeftX)}" y1="0" x2="${fmt(barSplitX)}" y2="0">
            <stop offset="0%" stop-color="${palette.accentRose}" />
            <stop offset="100%" stop-color="${palette.accentBlue}" />
        </linearGradient>
        <mask id="hero-mark-mask" maskUnits="userSpaceOnUse" x="0" y="0" width="180" height="180">
            <path d="${LAMBDA_PATH}" fill="#ffffff" />
        </mask>
        <filter id="hero-blur-lg" x="-60%" y="-60%" width="220%" height="220%" color-interpolation-filters="sRGB">
            <feGaussianBlur stdDeviation="20" />
        </filter>
        <filter id="hero-blur-md" x="-60%" y="-60%" width="220%" height="220%" color-interpolation-filters="sRGB">
            <feGaussianBlur stdDeviation="14" />
        </filter>
    </defs>
    <rect width="${layout.width}" height="${layout.height}" fill="${palette.outerBg}" />
    <rect x="${layout.framePad}" y="${layout.framePad}" width="${layout.frameW}" height="${layout.frameH}" rx="14" fill="${palette.innerBg}" />
    <g clip-path="url(#frame-clip)">
        <rect x="${layout.framePad}" y="${layout.framePad}" width="${layout.frameW}" height="${layout.frameH}" fill="url(#draft-grid)" />
        <g stroke="url(#h-datum-fade)" stroke-width="1" fill="none">
            <line x1="${hLineX0}" y1="${fmt(layout.capY)}" x2="${hLineX1}" y2="${fmt(layout.capY)}" />
            <line x1="${hLineX0}" y1="${fmt(layout.baseY)}" x2="${hLineX1}" y2="${fmt(layout.baseY)}" />
        </g>
        <line x1="${fmt(layout.wmOx - 24)}" y1="${fmt(layout.xHeightY)}" x2="${fmt(layout.wmRightX + 24)}" y2="${fmt(layout.xHeightY)}" stroke="${palette.datumLine}" stroke-opacity="0.45" stroke-width="1" stroke-dasharray="4 6" />
        <g stroke="url(#v-datum-fade)" stroke-width="1" fill="none">
            <line x1="${fmt(layout.botLeftX)}" y1="60" x2="${fmt(layout.botLeftX)}" y2="520" />
            <line x1="${fmt(layout.botRightX)}" y1="60" x2="${fmt(layout.botRightX)}" y2="520" />
            <line x1="${fmt(layout.wmOx)}" y1="60" x2="${fmt(layout.wmOx)}" y2="520" />
        </g>
        <g stroke="${palette.rayLine}" stroke-width="1" fill="none" mask="url(#ray-mask)">
            <line x1="${fmt(rightRayX0)}" y1="${rayY0}" x2="${fmt(rightRayX1)}" y2="${rayY1}" />
            <line x1="${fmt(leftRayX0)}" y1="${rayY0}" x2="${fmt(leftRayX1)}" y2="${rayY1}" />
        </g>
        <g stroke="${palette.tickColor}" stroke-opacity="0.85" stroke-width="1" fill="none">
${crosshairPaths}
        </g>
        <line x1="${fmt(layout.botLeftX)}" y1="${fmt(barY)}" x2="${fmt(barSplitX)}" y2="${fmt(barY)}" stroke="url(#accent-bar)" stroke-opacity="0.9" stroke-width="2" />
        <line x1="${fmt(barSplitX)}" y1="${fmt(barY)}" x2="${fmt(layout.wmRightX)}" y2="${fmt(barY)}" stroke="${palette.frameBorder}" stroke-opacity="0.7" stroke-width="1" />
    </g>
    <rect x="${layout.framePad}" y="${layout.framePad}" width="${layout.frameW}" height="${layout.frameH}" rx="14" fill="none" stroke="${palette.frameBorder}" stroke-width="1" />
    <g transform="translate(${fmt(layout.markOx)}, ${fmt(layout.markOy)}) scale(${fmtScale(layout.markScale)})">
        <g mask="url(#hero-mark-mask)">
            <rect width="180" height="180" fill="${colors.blue600}" />
            <circle cx="52" cy="42" r="58" fill="${colors.blue300}" filter="url(#hero-blur-lg)" />
            <circle cx="138" cy="144" r="62" fill="${colors.blue700}" filter="url(#hero-blur-lg)" />
            <circle cx="48" cy="136" r="46" fill="${colors.rose400}" filter="url(#hero-blur-md)" />
            <circle cx="128" cy="56" r="38" fill="${colors.green300}" opacity="0.55" filter="url(#hero-blur-md)" />
        </g>
    </g>
    <g fill="${palette.wordmark}" fill-rule="evenodd" transform="translate(${fmt(layout.wmOx)}, ${fmt(layout.originY)}) scale(${fmt(layout.lockupScale)})">
${wordmarkPaths}
    </g>
</svg>
`;
}

function fmt(value: number): string {
    return Number(value.toFixed(2)).toString();
}

function fmtScale(value: number): string {
    return Number(value.toFixed(4)).toString();
}
