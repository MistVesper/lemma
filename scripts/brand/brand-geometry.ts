export interface BrandColors {
    white: string;
    tileBottom: string;
    tileBorder: string;
    avatarBottom: string;
    blue300: string;
    blue400: string;
    blue500: string;
    blue600: string;
    blue700: string;
    rose400: string;
    rose500: string;
    green300: string;
}

/** Fixed artwork colors for the brand mesh mark, avatar, and app icons. */
export const BRAND_COLORS: BrandColors = {
    white: "#ffffff",
    tileBottom: "#f9f9f8",
    tileBorder: "#dad9d6",
    avatarBottom: "#f6f5f2",
    blue300: "#8bbcfb",
    blue400: "#64a2f3",
    blue500: "#3c81de",
    blue600: "#2164c2",
    blue700: "#16509f",
    rose400: "#e385a9",
    rose500: "#cb648e",
    green300: "#96ceb4",
};

/**
 * Dark-surface-calibrated mesh colors preserving hue identity on matte
 * charcoal.
 */
export const DARK_BRAND_COLORS: BrandColors = {
    ...BRAND_COLORS,
    blue300: "#9ac7ff",
    blue600: "#357ae0",
    blue700: "#2464c8",
    rose400: "#eb92b4",
    green300: "#a5dac2",
};

export interface WordmarkGlyphPath {
    x: number;
    d: string;
}

const PATH_L = "M 0 16 H 13.5 V 76 H 44 V 88 H 0 Z";
const PATH_E =
    "M 50.8 65.5 H 13.4 C 14.2 74.2, 19.6 79.2, 27.4 79.2 C 33.4 79.2, 37.8 76.6, 40.5 72.2 L 49.8 77.4 C 45.2 85.0, 37.4 89.4, 27.0 89.4 C 11.4 89.4, 1.0 78.2, 1.0 62.0 C 1.0 45.8, 11.4 34.6, 26.4 34.6 C 41.6 34.6, 51.2 45.6, 51.2 61.2 C 51.2 62.8, 51.0 64.2, 50.8 65.5 Z M 13.6 56.2 H 38.8 C 38.0 48.6, 33.2 44.4, 26.4 44.4 C 19.6 44.4, 14.6 48.8, 13.6 56.2 Z";
const PATH_M =
    "M 0 36 H 12.2 V 43.2 C 15.6 37.6, 21.4 34.6, 28.4 34.6 C 35.8 34.6, 41.4 38.0, 44.2 44.2 C 48.0 38.0, 54.2 34.6, 61.8 34.6 C 72.2 34.6, 78.4 41.8, 78.4 54.4 V 88 H 65.6 V 56.2 C 65.6 48.6, 61.8 45.0, 56.2 45.0 C 50.2 45.0, 45.6 49.4, 45.6 56.8 V 88 H 32.8 V 56.2 C 32.8 48.6, 29.0 45.0, 23.4 45.0 C 17.4 45.0, 12.8 49.4, 12.8 56.8 V 88 H 0 Z";
const PATH_A =
    "M 41.2 36 H 53.8 V 88 H 41.2 V 80.6 C 37.4 86.2, 31.0 89.4, 23.4 89.4 C 10.2 89.4, 1.0 78.0, 1.0 62.0 C 1.0 46.0, 10.2 34.6, 23.4 34.6 C 31.0 34.6, 37.4 37.8, 41.2 43.4 Z M 27.4 45.4 C 19.4 45.4, 13.8 52.2, 13.8 62.0 C 13.8 71.8, 19.4 78.6, 27.4 78.6 C 35.4 78.6, 41.2 71.8, 41.2 62.0 C 41.2 52.2, 35.4 45.4, 27.4 45.4 Z";

export const WORDMARK_GLYPHS: readonly WordmarkGlyphPath[] = [
    { x: 0, d: PATH_L },
    { x: 48, d: PATH_E },
    { x: 107, d: PATH_M },
    { x: 194, d: PATH_M },
    { x: 280, d: PATH_A },
];

export const WORDMARK_RIGHT_X = 333.8;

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
    {
        cx: 128,
        cy: 56,
        r: 38,
        sigma: 14,
        opacity: 0.55,
        color: (c) => c.green300,
    },
];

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

/**
 * Renders the Android adaptive launcher foreground vector (`108x108dp`,
 * centered inside `66dp` safe zone).
 */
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

/**
 * Renders the Android 13+ single-path monochrome adaptive launcher icon
 * (`108x108dp`).
 */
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
