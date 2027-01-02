import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";

import { ROOT_DIR } from "../shared/repository.ts";
import {
    findDrawableProblems,
    renderAndroidDrawables,
} from "./android-drawables.ts";
import { loadBrandPaths, readBrandPaths } from "./brand-icon.ts";
import { expandPathData } from "./expand-path-data.ts";
import { loadLucideIcon, resolveIconName } from "./lucide-icon.ts";
import {
    renderBrandDrawable,
    renderVectorDrawable,
} from "./render-vector-drawable.ts";
import type { IconShape } from "./render-vector-drawable.ts";

const pathDataOf = (shape: IconShape): string | undefined =>
    /android:pathData="([^"]*)"/u.exec(
        renderVectorDrawable("probe", [shape]),
    )?.[1];

const CONVERSIONS: [string, IconShape, string][] = [
    ["path", ["path", { d: "m2 2 20 20", key: "a" }], "m2 2 20 20"],
    [
        "circle",
        ["circle", { cx: "12", cy: "12", r: "3" }],
        "M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0z",
    ],
    [
        "ellipse",
        ["ellipse", { cx: "12", cy: "5", rx: "9", ry: "3" }],
        "M3 5a9 3 0 1 0 18 0a9 3 0 1 0 -18 0z",
    ],
    [
        "square rect",
        ["rect", { x: "3", y: "4", width: "18", height: "16" }],
        "M3 4h18v16h-18z",
    ],
    [
        "rect with one corner radius",
        ["rect", { x: "4", y: "8", width: "16", height: "12", rx: "2" }],
        "M6 8h12a2 2 0 0 1 2 2v8a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-8a2 2 0 0 1 2 -2z",
    ],
    [
        "line",
        ["line", { x1: "4", y1: "12", x2: "20", y2: "12.5" }],
        "M4 12L20 12.5",
    ],
    ["polyline", ["polyline", { points: "4 17 10,11 4 5" }], "M4 17L10 11L4 5"],
    ["polygon", ["polygon", { points: "6 3 20 12 6 21" }], "M6 3L20 12L6 21z"],
];

for (const [name, shape, expected] of CONVERSIONS) {
    void test(`renderVectorDrawable converts a ${name}`, () => {
        assert.equal(pathDataOf(shape), expected);
    });
}

void test("renderVectorDrawable strokes a 24dp vector with round 1.75 lines", () => {
    assert.equal(
        renderVectorDrawable("minus", [["path", { d: "M5 12h14" }]]),
        `<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
    <path
        android:fillColor="#00000000"
        android:pathData="M5 12h14"
        android:strokeColor="#FF000000"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:strokeWidth="1.75" />
</vector>
`,
    );
});

const REJECTIONS: [string, IconShape, RegExp][] = [
    ["an unsupported tag", ["text", {}], /probe: unsupported SVG tag <text>/u],
    [
        "an unsupported attribute",
        ["path", { d: "M0 0", transform: "scale(2)" }],
        /unsupported attribute transform on <path>/u,
    ],
    [
        "a filled path",
        ["path", { d: "M0 0h4v4z", fill: "currentColor" }],
        /unsupported filled <path>/u,
    ],
    [
        "a filled circle wider than its stroke",
        ["circle", { cx: "12", cy: "12", r: "1", fill: "currentColor" }],
        /unsupported filled <circle>/u,
    ],
    [
        "path data over 800 characters",
        ["path", { d: `M0 0${"h1".repeat(400)}` }],
        /pathData has 804 characters/u,
    ],
    ["a missing attribute", ["circle", { cx: "1", cy: "1" }], /has no r/u],
    [
        "malformed points",
        ["polyline", { points: "1 2 3" }],
        /malformed points/u,
    ],
    [
        "a value that is not a number",
        ["circle", { cx: "50%", cy: "1", r: "1" }],
        /"50%" is not a number/u,
    ],
];

for (const [name, shape, message] of REJECTIONS) {
    void test(`renderVectorDrawable rejects ${name}`, () => {
        assert.throws(() => renderVectorDrawable("probe", [shape]), message);
    });
}

void test("renderVectorDrawable accepts a filled dot its stroke covers", () => {
    assert.equal(
        pathDataOf([
            "circle",
            { cx: "13.5", cy: "6.5", r: ".5", fill: "currentColor" },
        ]),
        "M13 6.5a0.5 0.5 0 1 0 1 0a0.5 0.5 0 1 0 -1 0z",
    );
});

void test("loadLucideIcon follows the alias of a renamed icon", async () => {
    assert.equal(resolveIconName("trash-2"), "trash");
    assert.deepEqual(
        await loadLucideIcon("trash-2"),
        await loadLucideIcon("trash"),
    );
});

void test("the repository drawables match the manifest", async () => {
    assert.deepEqual(
        findDrawableProblems(
            path.join(ROOT_DIR, "android-native/src/main/res/drawable"),
            await renderAndroidDrawables(),
        ),
        [],
    );
});

void test("findDrawableProblems reports stale, missing, and unlisted icons", (t) => {
    const directory = fs.mkdtempSync(path.join(os.tmpdir(), "lemma-icons-"));
    t.after(() => fs.rmSync(directory, { recursive: true }));
    for (const file of ["icon_x.xml", "icon_extra.xml", "icon_stop.xml"]) {
        fs.writeFileSync(path.join(directory, file), "stale");
    }
    for (const file of ["brand_old.xml", "brand_claude.xml", "ic_logo.xml"]) {
        fs.writeFileSync(path.join(directory, file), "brand");
    }

    assert.deepEqual(
        findDrawableProblems(
            directory,
            new Map([
                ["icon_menu.xml", "menu"],
                ["icon_x.xml", "x"],
                ["brand_zai.xml", "zai"],
            ]),
        ),
        [
            "icon_menu.xml: missing",
            "icon_x.xml: out of date",
            "brand_zai.xml: missing",
            "brand_old.xml: neither generated nor in HAND_AUTHORED_DRAWABLES",
            "icon_extra.xml: neither generated nor in HAND_AUTHORED_DRAWABLES",
        ],
    );
});

void test("expandPathData separates arc flags and packed decimals", () => {
    assert.equal(
        expandPathData("probe", "M9.2 8.658v-.26a.797.797 0 00-.856 0L1 2z"),
        "M9.2,8.658v-0.26a0.797,0.797,0,0,0,-0.856,0L1,2z",
    );
    assert.equal(
        expandPathData("probe", "m1-2a1 1 0 110 3 2 2 0 012.5.5"),
        "m1,-2a1,1,0,1,1,0,3,2,2,0,0,1,2.5,0.5",
    );
    for (const data of ["M1", "z1", "a1 1 0 2 0 1 1", "M1 ?", "b1"]) {
        assert.throws(() => expandPathData("probe", data), /probe: /u, data);
    }
});

void test("readBrandPaths accepts only plain paths on the 24-unit grid", () => {
    const root = '<svg fill-rule="evenodd" viewBox="0 0 24 24">';
    assert.deepEqual(
        readBrandPaths(
            "probe",
            `${root}<title>Probe</title><path d="M0 0z"></path><path d="M1 1z"></path></svg>`,
        ),
        ["M0 0z", "M1 1z"],
    );
    for (const svg of [
        `${root}</svg>`,
        `${root}<path d="M0 0z" fill="red"></path></svg>`,
        `${root}<path d="M0 0z"></path><circle r="1"></circle></svg>`,
        '<svg viewBox="0 0 24 24"><path d="M0 0z"></path></svg>',
        '<svg fill-rule="evenodd" viewBox="0 0 32 32"><path d="M0 0z"></path></svg>',
    ]) {
        assert.throws(() => readBrandPaths("probe", svg), /probe: expected/u);
    }
    assert.equal(loadBrandPaths("kimi").length, 2);
});

void test("renderBrandDrawable fills each path and silences long path data", () => {
    const short = renderBrandDrawable(["M0,0z", "M1,1z"]);
    assert.equal(short.match(/android:fillType="evenOdd"/gu)?.length, 2);
    assert.doesNotMatch(short, /VectorPath/u);
    assert.match(
        renderBrandDrawable([`M0,0${"h1".repeat(400)}`]),
        /tools:ignore="VectorPath">/u,
    );
});
