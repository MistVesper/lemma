import assert from "node:assert/strict";
import test from "node:test";

import {
    BRAND_COLORS,
    DARK_BRAND_COLORS,
    LAMBDA_PATH,
    LAMBDA_VERTICES,
    WORDMARK_GLYPHS,
    renderAndroidBackgroundXml,
    renderAndroidForegroundXml,
    renderAndroidMonochromeXml,
    renderMarkSvg,
    renderMonoMarkSvg,
} from "./brand-geometry.ts";

function slope(
    a: readonly [number, number],
    b: readonly [number, number],
): number {
    return (b[1] - a[1]) / (b[0] - a[0]);
}

void test("LAMBDA_VERTICES maintains exact ±2:1 diagonal slopes and collinear inner spine", () => {
    assert.equal(LAMBDA_VERTICES.length, 9);

    assert.equal(slope(LAMBDA_VERTICES[1]!, LAMBDA_VERTICES[2]!), 2);
    assert.equal(slope(LAMBDA_VERTICES[4]!, LAMBDA_VERTICES[3]!), 2);
    assert.equal(slope(LAMBDA_VERTICES[7]!, LAMBDA_VERTICES[4]!), 2);
    assert.equal(slope(LAMBDA_VERTICES[7]!, LAMBDA_VERTICES[6]!), -2);
    assert.equal(slope(LAMBDA_VERTICES[4]!, LAMBDA_VERTICES[5]!), -2);
});

void test("brand SVG, wordmark, and Android vector outputs reference brand colors", () => {
    const mark = renderMarkSvg(BRAND_COLORS);
    assert.match(mark, new RegExp(BRAND_COLORS.blue600, "u"));
    assert.match(mark, new RegExp(BRAND_COLORS.rose400, "u"));

    const mono = renderMonoMarkSvg();
    assert.ok(mono.includes(LAMBDA_PATH));
    assert.ok(mono.includes('fill="currentColor"'));

    assert.equal(WORDMARK_GLYPHS.length, 5);
    assert.notEqual(DARK_BRAND_COLORS.blue700, BRAND_COLORS.blue700);

    const bgXml = renderAndroidBackgroundXml(BRAND_COLORS);
    const fgXml = renderAndroidForegroundXml(BRAND_COLORS);
    const monoXml = renderAndroidMonochromeXml();
    assert.ok(bgXml.includes(BRAND_COLORS.white.toUpperCase()));
    assert.ok(fgXml.includes(`android:pathData="${LAMBDA_PATH}"`));
    assert.ok(monoXml.includes(`android:pathData="${LAMBDA_PATH}"`));
});
