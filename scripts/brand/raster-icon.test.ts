import assert from "node:assert/strict";
import path from "node:path";
import test from "node:test";
import { ROOT_DIR } from "../shared/repository.ts";
import { readBrandColors } from "./brand-geometry.ts";
import {
    encodeIcns,
    encodeIco,
    encodePng,
} from "./icon-containers.ts";
import { renderTileRgba } from "./raster-icon.ts";

const TOKENS_PATH = path.join(ROOT_DIR, "design/tokens.json");

void test("renderTileRgba produces opaque interior pixels and transparent corners", () => {
    const colors = readBrandColors(TOKENS_PATH);
    const size = 64;
    const rgba = renderTileRgba(size, colors, "squircle");
    assert.equal(rgba.length, size * size * 4);
    assert.equal(rgba[3], 0);
    const centerAlpha = rgba[(32 * size + 32) * 4 + 3];
    assert.equal(centerAlpha, 255);

    const circle = renderTileRgba(48, colors, "circle");
    assert.equal(circle[3], 0);
    assert.equal(circle[(24 * 48 + 24) * 4 + 3], 255);
});

void test("encodePng, encodeIco, and encodeIcns emit valid binary headers", () => {
    const colors = readBrandColors(TOKENS_PATH);
    const png16 = encodePng(16, 16, renderTileRgba(16, colors, "squircle"));
    const png256 = encodePng(32, 32, renderTileRgba(32, colors, "squircle"));

    assert.deepEqual([...png16.subarray(0, 8)], [137, 80, 78, 71, 13, 10, 26, 10]);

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
