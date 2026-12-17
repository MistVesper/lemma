import assert from "node:assert/strict";
import test from "node:test";

import { BRAND_COLORS } from "./brand-geometry.ts";
import { encodeIcns, encodeIco, encodePng } from "./icon-containers.ts";
import { renderAvatarRgba, renderTileRgba } from "./raster-icon.ts";

void test("renderTileRgba produces opaque interior pixels and transparent corners", () => {
    const size = 64;
    const rgba = renderTileRgba(size, BRAND_COLORS);
    assert.equal(rgba.length, size * size * 4);
    assert.equal(rgba[3], 0);
    const centerAlpha = rgba[(32 * size + 32) * 4 + 3];
    assert.equal(centerAlpha, 255);
});

void test("renderAvatarRgba produces opaque full-bleed alabaster background and centered mark", () => {
    const size = 64;
    const rgba = renderAvatarRgba(size, BRAND_COLORS);
    assert.equal(rgba.length, size * size * 4);
    assert.equal(rgba[0], 255);
    assert.equal(rgba[1], 255);
    assert.equal(rgba[2], 255);
    assert.equal(rgba[3], 255);

    const botLeftIdx = (size - 1) * size * 4;
    assert.equal(rgba[botLeftIdx + 3], 255);
    assert.ok(rgba[botLeftIdx]! < 255);

    const centerIdx = (32 * size + 32) * 4;
    assert.equal(rgba[centerIdx + 3], 255);
    assert.ok(rgba[centerIdx]! < 200);
});

void test("encodePng, encodeIco, and encodeIcns emit valid binary headers", () => {
    const png16 = encodePng(16, 16, renderTileRgba(16, BRAND_COLORS));
    const png256 = encodePng(32, 32, renderTileRgba(32, BRAND_COLORS));

    assert.deepEqual(
        [...png16.subarray(0, 8)],
        [137, 80, 78, 71, 13, 10, 26, 10],
    );

    const ico = encodeIco([
        { size: 16, png: png16 },
        { size: 256, png: png256 },
    ]);
    assert.equal(ico.readUInt16LE(2), 1);
    assert.equal(ico.readUInt16LE(4), 2);
    assert.equal(ico[6], 16);
    assert.equal(ico[22], 0);

    const icns = encodeIcns([{ type: "icp4", png: png16 }]);
    assert.equal(icns.subarray(0, 4).toString("ascii"), "icns");
    assert.equal(icns.readUInt32BE(4), icns.length);
});
