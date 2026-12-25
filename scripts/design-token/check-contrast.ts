import { THEMES } from "./read-theme.ts";
import type { Theme, ThemeName } from "./read-theme.ts";

const MIN_CONTRAST = 4.5;
const MIN_TERTIARY_INTERACTIVE_CONTRAST = 3.8;

/** From the page canvas up; relative luminance rises along it in dark mode. */
const SURFACE_LADDER = [
    "canvas",
    "surface-low",
    "surface",
    "surface-high",
    "fill",
    "hover",
    "selected",
] as const;

const INTERACTIVE_SURFACES: ReadonlySet<string> = new Set([
    "hover",
    "selected",
]);

const TEXT_ROLES = [
    "text",
    "text-secondary",
    "primary",
    "brand",
    "danger",
    "success",
    "warning",
] as const;

/**
 * Verifies that text and status roles reach 4.5:1 on every surface,
 * `text-tertiary` 4.5:1 on static surfaces and 3.8:1 on `hover` and `selected`,
 * and `on-primary` 4.5:1 on `primary`; that dark surfaces get lighter from
 * `canvas` to `selected`; and that `outline` stands out from `surface` more
 * than `border` does. Throws an error listing every violation.
 */
export function checkThemeContrast(themes: Record<ThemeName, Theme>): void {
    const failures = [
        ...THEMES.flatMap((name) => textFailures(themes[name], name)),
        ...THEMES.flatMap((name) => outlineFailures(themes[name], name)),
        ...ladderFailures(themes.dark),
    ];
    if (failures.length > 0) {
        throw new Error(
            `Theme contrast check failed:\n  ${failures.join("\n  ")}`,
        );
    }
}

/** Computes the WCAG 2.1 contrast ratio between two `#rrggbb` colors. */
export function contrastRatio(hexA: string, hexB: string): number {
    const lumA = relativeLuminance(hexA);
    const lumB = relativeLuminance(hexB);
    return (Math.max(lumA, lumB) + 0.05) / (Math.min(lumA, lumB) + 0.05);
}

function textFailures(theme: Theme, themeName: ThemeName): string[] {
    const pairs = [
        ...TEXT_ROLES.flatMap((role) =>
            SURFACE_LADDER.map((surface) => ({
                role,
                surface,
                min: MIN_CONTRAST,
            })),
        ),
        ...SURFACE_LADDER.map((surface) => ({
            role: "text-tertiary",
            surface,
            min: INTERACTIVE_SURFACES.has(surface)
                ? MIN_TERTIARY_INTERACTIVE_CONTRAST
                : MIN_CONTRAST,
        })),
        { role: "on-primary", surface: "primary", min: MIN_CONTRAST },
    ];
    return pairs.flatMap(({ role, surface, min }) => {
        const fg = requireOpaqueColor(theme, themeName, role);
        const bg = requireOpaqueColor(theme, themeName, surface);
        const ratio = contrastRatio(fg, bg);
        return ratio < min
            ? [
                  `${themeName}: ${role} (${fg}) on ${surface} (${bg}) is ${ratio.toFixed(2)}:1 (< ${min}:1)`,
              ]
            : [];
    });
}

function outlineFailures(theme: Theme, themeName: ThemeName): string[] {
    const surface = requireOpaqueColor(theme, themeName, "surface");
    const outline = requireOpaqueColor(theme, themeName, "outline");
    const border = requireOpaqueColor(theme, themeName, "border");
    return contrastRatio(outline, surface) > contrastRatio(border, surface)
        ? []
        : [
              `${themeName}: outline (${outline}) must contrast with surface (${surface}) more than border (${border})`,
          ];
}

function ladderFailures(dark: Theme): string[] {
    return SURFACE_LADDER.slice(1).flatMap((role, index) => {
        const below = SURFACE_LADDER[index] ?? role;
        const lower = requireOpaqueColor(dark, "dark", below);
        const upper = requireOpaqueColor(dark, "dark", role);
        return relativeLuminance(lower) < relativeLuminance(upper)
            ? []
            : [
                  `dark: ${role} (${upper}) must be lighter than ${below} (${lower})`,
              ];
    });
}

function requireOpaqueColor(
    theme: Theme,
    themeName: ThemeName,
    role: string,
): string {
    const hex = theme.get(role);
    if (hex === undefined || hex.length !== 7) {
        throw new Error(
            `${themeName}.${role} must be defined as an opaque #rrggbb color`,
        );
    }
    return hex;
}

function relativeLuminance(hex: string): number {
    const r = channelLuminance(Number.parseInt(hex.slice(1, 3), 16) / 255);
    const g = channelLuminance(Number.parseInt(hex.slice(3, 5), 16) / 255);
    const b = channelLuminance(Number.parseInt(hex.slice(5, 7), 16) / 255);
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function channelLuminance(srgb: number): number {
    return srgb <= 0.03928 ? srgb / 12.92 : ((srgb + 0.055) / 1.055) ** 2.4;
}
