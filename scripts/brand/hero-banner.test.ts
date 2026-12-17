import assert from "node:assert/strict";
import test from "node:test";

import {
    DARK_BRAND_COLORS,
    LAMBDA_PATH,
    WORDMARK_GLYPHS,
} from "./brand-geometry.ts";
import { DARK_DRAFTING_PALETTE, renderHeroBannerSvg } from "./hero-banner.ts";

void test("renderHeroBannerSvg emits matte-charcoal drafting SVG without outer glow", () => {
    const hero = renderHeroBannerSvg(DARK_BRAND_COLORS, DARK_DRAFTING_PALETTE);

    assert.ok(hero.includes('viewBox="0 0 1600 580"'));
    assert.ok(hero.includes(DARK_DRAFTING_PALETTE.outerBg));
    assert.ok(hero.includes(DARK_DRAFTING_PALETTE.innerBg));
    assert.ok(hero.includes(DARK_DRAFTING_PALETTE.wordmark));
    assert.ok(hero.includes(LAMBDA_PATH));
    for (const glyph of WORDMARK_GLYPHS) {
        assert.ok(hero.includes(glyph.d));
    }
    assert.ok(!hero.includes("feDropShadow"));
    assert.ok(!hero.includes("aura-"));
});
