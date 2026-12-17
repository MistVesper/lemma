import assert from "node:assert/strict";
import test from "node:test";

import { WORDMARK_GLYPHS } from "./brand-geometry.ts";
import { parseSvgPathToContours } from "./svg-path.ts";
import { sdGlyph } from "./vector-raster.ts";

void test("parseSvgPathToContours parses multi-contour cubic paths for even-odd SDF", () => {
    const glyphE = WORDMARK_GLYPHS[1]!;
    const shape = parseSvgPathToContours(glyphE.d, 0, 0, 16);

    assert.equal(shape.contours.length, 2);
    assert.ok(shape.minX >= 0 && shape.maxX <= 52);
    assert.ok(sdGlyph(26, 51, shape) > 0);
    assert.ok(sdGlyph(8, 62, shape) < 0);
});
