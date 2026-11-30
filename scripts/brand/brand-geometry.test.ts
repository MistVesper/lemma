import assert from "node:assert/strict";
import path from "node:path";
import test from "node:test";
import { ROOT_DIR } from "../shared/repository.ts";
import {
    LAMBDA_PATH,
    LAMBDA_VERTICES,
    readBrandColors,
    renderAndroidBackgroundXml,
    renderAndroidForegroundXml,
    renderAndroidMonochromeXml,
    renderHeroBannerSvg,
    renderMarkSvg,
    renderMonoMarkSvg,
} from "./brand-geometry.ts";

const TOKENS_PATH = path.join(ROOT_DIR, "design/tokens.json");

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

void test("brand SVG and Android vector outputs reference tokens.json colors", () => {
    const colors = readBrandColors(TOKENS_PATH);
    const mark = renderMarkSvg(colors);
    assert.match(mark, new RegExp(colors.blue600, "u"));
    assert.match(mark, new RegExp(colors.rose400, "u"));

    const mono = renderMonoMarkSvg();
    assert.ok(mono.includes(LAMBDA_PATH));
    assert.ok(mono.includes('fill="currentColor"'));

    const hero = renderHeroBannerSvg(colors);
    assert.ok(hero.includes('viewBox="0 0 1600 580"'));

    const bgXml = renderAndroidBackgroundXml(colors);
    const fgXml = renderAndroidForegroundXml(colors);
    const monoXml = renderAndroidMonochromeXml();
    assert.ok(bgXml.includes(colors.white.toUpperCase()));
    assert.ok(fgXml.includes(`android:pathData="${LAMBDA_PATH}"`));
    assert.ok(monoXml.includes(`android:pathData="${LAMBDA_PATH}"`));
});
