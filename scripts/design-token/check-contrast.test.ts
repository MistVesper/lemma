import assert from "node:assert/strict";
import path from "node:path";
import test from "node:test";

import { ROOT_DIR } from "../shared/repository.ts";
import { checkThemeContrast, contrastRatio } from "./check-contrast.ts";
import { readThemes } from "./read-theme.ts";
import type { ThemeName } from "./read-theme.ts";
import { generateDesktopTs } from "./render-tokens.ts";
import { readGroup, readTokenFile } from "./token-tree.ts";

function repositoryThemes() {
    const tokensPath = path.join(ROOT_DIR, "design/tokens.json");
    return readThemes(readTokenFile(tokensPath), tokensPath);
}

void test("contrastRatio computes WCAG luminance ratios", () => {
    assert.equal(contrastRatio("#ffffff", "#000000"), 21);
    assert.equal(contrastRatio("#171717", "#171717"), 1);
});

void test("repository tokens pass the contrast standard", () => {
    assert.doesNotThrow(() => checkThemeContrast(repositoryThemes()));
});

const VIOLATIONS: [string, ThemeName, string, string, RegExp][] = [
    [
        "low-contrast text roles",
        "light",
        "brand",
        "#8abfff",
        /light: brand \(#8abfff\) on canvas/u,
    ],
    [
        "tertiary text below 4.5:1 on a static surface",
        "light",
        "text-tertiary",
        "#707070",
        /light: text-tertiary \(#707070\) on fill .* \(< 4\.5:1\)/u,
    ],
    [
        "tertiary text below 3.8:1 on an interactive surface",
        "dark",
        "selected",
        "#3e3e3e",
        /dark: text-tertiary \(#969696\) on selected .* \(< 3\.8:1\)/u,
    ],
    [
        "low-contrast text on primary",
        "dark",
        "on-primary",
        "#969696",
        /dark: on-primary \(#969696\) on primary/u,
    ],
    [
        "dark surfaces out of luminance order",
        "dark",
        "surface-high",
        "#181818",
        /dark: surface-high \(#181818\) must be lighter than surface/u,
    ],
    [
        "an outline no stronger than the border",
        "light",
        "outline",
        "#e8e8e8",
        /light: outline \(#e8e8e8\) must contrast with surface/u,
    ],
];

for (const [name, themeName, role, color, message] of VIOLATIONS) {
    void test(`checkThemeContrast rejects ${name}`, () => {
        const themes = repositoryThemes();
        themes[themeName].set(role, color);
        assert.throws(() => checkThemeContrast(themes), message);
    });
}

void test("generateDesktopTs emits window roles and derived scrim opacity", () => {
    const output = generateDesktopTs(repositoryThemes());
    assert.match(
        output,
        /light: \{ canvas: "#\w{6}", surfaceLow: "#\w{6}", text: "#\w{6}", scrimOpacity: 0\.32 \}/u,
    );
    assert.match(
        output,
        /dark: \{ canvas: "#\w{6}", surfaceLow: "#\w{6}", text: "#\w{6}", scrimOpacity: 0\.5 \}/u,
    );
});

void test("generateDesktopTs treats opaque scrim hex as opacity 1", () => {
    const themes = repositoryThemes();
    themes.light.set("scrim", "#000000");
    assert.match(
        generateDesktopTs(themes),
        /light: \{[^}]*scrimOpacity: 1 \}/u,
    );
});

void test("readThemes rejects unreferenced palette entries", () => {
    const tokensPath = path.join(ROOT_DIR, "design/tokens.json");
    const raw = structuredClone(readTokenFile(tokensPath));
    Reflect.set(readGroup(raw, "palette", tokensPath), "orphan", {
        $value: "#123456",
    });
    assert.throws(() => readThemes(raw, tokensPath), /unused: orphan/u);
});
