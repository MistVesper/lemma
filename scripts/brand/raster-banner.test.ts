import assert from "node:assert/strict";
import test from "node:test";

import { DARK_BRAND_COLORS } from "./brand-geometry.ts";
import { DARK_DRAFTING_PALETTE } from "./hero-banner.ts";
import { renderSocialPreviewRgba } from "./raster-banner.ts";

void test("renderSocialPreviewRgba emits opaque matte-charcoal canvas with light wordmark pixels", () => {
    const width = 320;
    const height = 160;
    const rgba = renderSocialPreviewRgba(
        width,
        height,
        DARK_BRAND_COLORS,
        DARK_DRAFTING_PALETTE,
    );
    assert.equal(rgba.length, width * height * 4);
    assert.equal(rgba[0], 0x12);
    assert.equal(rgba[1], 0x12);
    assert.equal(rgba[2], 0x11);
    assert.equal(rgba[3], 255);

    let brightWordmarkPixels = 0;
    for (let i = 0; i < rgba.length; i += 4) {
        if (rgba[i]! >= 230 && rgba[i + 1]! >= 230 && rgba[i + 2]! >= 230) {
            brightWordmarkPixels += 1;
        }
    }
    assert.ok(brightWordmarkPixels > 100);
});
