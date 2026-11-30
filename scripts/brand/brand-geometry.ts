import { readPalette } from "../design-token/read-theme.ts";
import { readTokenFile } from "../design-token/token-tree.ts";

export interface BrandColors {
    white: string;
    tileBottom: string;
    tileBorder: string;
    blue300: string;
    blue400: string;
    blue500: string;
    blue600: string;
    blue700: string;
    rose400: string;
    rose500: string;
    green300: string;
}

export const LAMBDA_VERTICES: readonly (readonly [number, number])[] = [
    [42, 28],
    [88, 28],
    [150, 152],
    [120, 152],
    [87, 86],
    [62, 136],
    [32, 136],
    [72, 56],
    [42, 56],
];

export const LAMBDA_PATH =
    "M 42 28 H 88 L 150 152 H 120 L 87 86 L 62 136 H 32 L 72 56 H 42 Z";

export interface MeshOrb {
    cx: number;
    cy: number;
    r: number;
    sigma: number;
    opacity: number;
    color: (colors: BrandColors) => string;
}

export const MESH_ORBS: readonly MeshOrb[] = [
    { cx: 52, cy: 42, r: 58, sigma: 20, opacity: 1, color: (c) => c.blue300 },
    { cx: 138, cy: 144, r: 62, sigma: 20, opacity: 1, color: (c) => c.blue700 },
    { cx: 48, cy: 136, r: 46, sigma: 14, opacity: 1, color: (c) => c.rose400 },
    { cx: 128, cy: 56, r: 38, sigma: 14, opacity: 0.55, color: (c) => c.green300 },
];

/** Reads the brand palette colors directly from `design/tokens.json`. */
export function readBrandColors(tokensPath: string): BrandColors {
    const palette = readPalette(readTokenFile(tokensPath), tokensPath);
    const pick = (key: string): string => {
        const hex = palette.get(key);
        if (hex === undefined) {
            throw new Error(`Missing palette.${key} in ${tokensPath}`);
        }
        return hex.toLowerCase();
    };
    return {
        white: pick("white"),
        tileBottom: pick("neutral-light.2"),
        tileBorder: pick("neutral-light.6"),
        blue300: pick("blue.300"),
        blue400: pick("blue.400"),
        blue500: pick("blue.500"),
        blue600: pick("blue.600"),
        blue700: pick("blue.700"),
        rose400: pick("rose.400"),
        rose500: pick("rose.500"),
        green300: pick("green.300"),
    };
}

/** Renders the full-color mesh lambda mark SVG (`180x180` transparent canvas). */
export function renderMarkSvg(colors: BrandColors): string {
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 180 180" width="180" height="180">
    <defs>
        <mask id="mark-mask" maskUnits="userSpaceOnUse" x="0" y="0" width="180" height="180">
            <path d="${LAMBDA_PATH}" fill="#ffffff" />
        </mask>
        <filter id="blur-lg" x="-50%" y="-50%" width="200%" height="200%" color-interpolation-filters="sRGB">
            <feGaussianBlur stdDeviation="20" />
        </filter>
        <filter id="blur-md" x="-50%" y="-50%" width="200%" height="200%" color-interpolation-filters="sRGB">
            <feGaussianBlur stdDeviation="14" />
        </filter>
    </defs>
    <g mask="url(#mark-mask)">
        <rect width="180" height="180" fill="${colors.blue600}" />
        <circle cx="52" cy="42" r="58" fill="${colors.blue300}" filter="url(#blur-lg)" />
        <circle cx="138" cy="144" r="62" fill="${colors.blue700}" filter="url(#blur-lg)" />
        <circle cx="48" cy="136" r="46" fill="${colors.rose400}" filter="url(#blur-md)" />
        <circle cx="128" cy="56" r="38" fill="${colors.green300}" opacity="0.55" filter="url(#blur-md)" />
    </g>
</svg>
`;
}

/** Renders the single-path monochrome lambda mark SVG (`fill="currentColor"`). */
export function renderMonoMarkSvg(): string {
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 180 180" width="180" height="180" fill="currentColor">
    <path d="${LAMBDA_PATH}" />
</svg>
`;
}

/** Renders the `1600x580` dark hero banner SVG with blueprint grid, radial aura, and framing reticles. */
export function renderHeroBannerSvg(colors: BrandColors): string {
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 580" width="1600" height="580">
    <defs>
        <radialGradient id="bg-base" cx="50%" cy="50%" r="70%">
            <stop offset="0%" stop-color="#14151c" />
            <stop offset="55%" stop-color="#0e0f13" />
            <stop offset="100%" stop-color="#090a0d" />
        </radialGradient>
        <pattern id="minor-grid" width="32" height="32" patternUnits="userSpaceOnUse">
            <path d="M 32 0 L 0 0 0 32" fill="none" stroke="#ffffff" stroke-opacity="0.026" stroke-width="1" />
        </pattern>
        <pattern id="major-grid" width="160" height="160" patternUnits="userSpaceOnUse">
            <rect width="160" height="160" fill="url(#minor-grid)" />
            <path d="M 160 0 L 0 0 0 160" fill="none" stroke="${colors.blue300}" stroke-opacity="0.045" stroke-width="1" />
        </pattern>
        <radialGradient id="grid-fade" cx="50%" cy="50%" r="62%">
            <stop offset="0%" stop-color="#ffffff" stop-opacity="1" />
            <stop offset="68%" stop-color="#ffffff" stop-opacity="0.55" />
            <stop offset="100%" stop-color="#ffffff" stop-opacity="0.08" />
        </radialGradient>
        <mask id="grid-mask">
            <rect width="1600" height="580" fill="url(#grid-fade)" />
        </mask>
        <radialGradient id="aura-blue" cx="50%" cy="50%" r="50%">
            <stop offset="0%" stop-color="${colors.blue500}" stop-opacity="0.34" />
            <stop offset="38%" stop-color="${colors.blue600}" stop-opacity="0.16" />
            <stop offset="72%" stop-color="${colors.blue700}" stop-opacity="0.04" />
            <stop offset="100%" stop-color="${colors.blue700}" stop-opacity="0" />
        </radialGradient>
        <radialGradient id="aura-rose" cx="50%" cy="50%" r="50%">
            <stop offset="0%" stop-color="${colors.rose400}" stop-opacity="0.24" />
            <stop offset="45%" stop-color="${colors.rose500}" stop-opacity="0.09" />
            <stop offset="100%" stop-color="${colors.rose500}" stop-opacity="0" />
        </radialGradient>
        <mask id="hero-mark-mask" maskUnits="userSpaceOnUse" x="0" y="0" width="180" height="180">
            <path d="${LAMBDA_PATH}" fill="#ffffff" />
        </mask>
        <filter id="hero-blur-lg" x="-60%" y="-60%" width="220%" height="220%" color-interpolation-filters="sRGB">
            <feGaussianBlur stdDeviation="20" />
        </filter>
        <filter id="hero-blur-md" x="-60%" y="-60%" width="220%" height="220%" color-interpolation-filters="sRGB">
            <feGaussianBlur stdDeviation="14" />
        </filter>
        <filter id="hero-glow" x="-40%" y="-40%" width="180%" height="180%" color-interpolation-filters="sRGB">
            <feDropShadow dx="0" dy="8" stdDeviation="22" flood-color="${colors.blue500}" flood-opacity="0.32" />
        </filter>
    </defs>
    <rect width="1600" height="580" fill="url(#bg-base)" />
    <rect width="1600" height="580" fill="url(#major-grid)" mask="url(#grid-mask)" />
    <ellipse cx="818" cy="284" rx="340" ry="250" fill="url(#aura-blue)" />
    <ellipse cx="752" cy="324" rx="250" ry="190" fill="url(#aura-rose)" />
    <g stroke="${colors.blue300}" stroke-opacity="0.24" stroke-width="1.25" fill="none">
        <path d="M 36 68 V 36 H 68" />
        <path d="M 1532 36 H 1564 V 68" />
        <path d="M 36 512 V 544 H 68" />
        <path d="M 1532 544 H 1564 V 512" />
    </g>
    <path d="M 36 188 V 274 L 43 281 L 30 291 L 39 299 L 36 304 V 392" fill="none" stroke="${colors.blue400}" stroke-opacity="0.32" stroke-width="1.25" stroke-linejoin="round" />
    <path d="M 1564 188 V 274 L 1557 281 L 1570 291 L 1561 299 L 1564 304 V 392" fill="none" stroke="${colors.rose400}" stroke-opacity="0.30" stroke-width="1.25" stroke-linejoin="round" />
    <g transform="translate(675.8, 165.8) scale(1.38)" filter="url(#hero-glow)">
        <g mask="url(#hero-mark-mask)">
            <rect width="180" height="180" fill="${colors.blue600}" />
            <circle cx="52" cy="42" r="58" fill="${colors.blue300}" filter="url(#hero-blur-lg)" />
            <circle cx="138" cy="144" r="62" fill="${colors.blue700}" filter="url(#hero-blur-lg)" />
            <circle cx="48" cy="136" r="46" fill="${colors.rose400}" filter="url(#hero-blur-md)" />
            <circle cx="128" cy="56" r="38" fill="${colors.green300}" opacity="0.55" filter="url(#hero-blur-md)" />
        </g>
    </g>
</svg>
`;
}

/** Renders the Android adaptive launcher background vector (`108x108dp`). */
export function renderAndroidBackgroundXml(colors: BrandColors): string {
    return `<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:aapt="http://schemas.android.com/aapt"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <path android:pathData="M0,0h108v108h-108z">
        <aapt:attr name="android:fillColor">
            <gradient
                android:startX="54"
                android:startY="0"
                android:endX="54"
                android:endY="108"
                android:type="linear">
                <item android:offset="0" android:color="${colors.white.toUpperCase()}" />
                <item android:offset="1" android:color="${colors.tileBottom.toUpperCase()}" />
            </gradient>
        </aapt:attr>
    </path>
</vector>
`;
}

/** Renders the Android adaptive launcher foreground vector (`108x108dp`, centered inside `66dp` safe zone). */
export function renderAndroidForegroundXml(colors: BrandColors): string {
    return `<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:aapt="http://schemas.android.com/aapt"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <group
        android:translateX="24.3"
        android:translateY="24.3"
        android:scaleX="0.33"
        android:scaleY="0.33">
        <clip-path android:pathData="${LAMBDA_PATH}" />
        <path
            android:fillColor="${colors.blue600.toUpperCase()}"
            android:pathData="M0,0h180v180h-180z" />
${radialGradientPath(52, 42, 92, colors.blue300)}
${radialGradientPath(138, 144, 96, colors.blue700)}
${radialGradientPath(48, 136, 72, colors.rose400)}
${radialGradientPath(128, 56, 62, colors.green300, "8C", "48")}
    </group>
</vector>
`;
}

function radialGradientPath(
    cx: number,
    cy: number,
    r: number,
    hex: string,
    peakAlpha = "FF",
    midAlpha = "8C",
): string {
    const rgb = hex.slice(1).toUpperCase();
    return `        <path android:pathData="M0,0h180v180h-180z">
            <aapt:attr name="android:fillColor">
                <gradient
                    android:centerX="${cx}"
                    android:centerY="${cy}"
                    android:gradientRadius="${r}"
                    android:type="radial">
                    <item android:offset="0" android:color="#${peakAlpha}${rgb}" />
                    <item android:offset="0.55" android:color="#${midAlpha}${rgb}" />
                    <item android:offset="1" android:color="#00${rgb}" />
                </gradient>
            </aapt:attr>
        </path>`;
}

/** Renders the Android 13+ single-path monochrome adaptive launcher icon (`108x108dp`). */
export function renderAndroidMonochromeXml(): string {
    return `<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <group
        android:translateX="24.3"
        android:translateY="24.3"
        android:scaleX="0.33"
        android:scaleY="0.33">
        <path
            android:fillColor="#FF000000"
            android:pathData="${LAMBDA_PATH}" />
    </group>
</vector>
`;
}
