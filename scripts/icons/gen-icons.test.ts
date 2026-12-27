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
import { loadLucideIcon, resolveIconName } from "./lucide-icon.ts";
import { renderVectorDrawable } from "./render-vector-drawable.ts";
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
    fs.writeFileSync(path.join(directory, "brand_openai.xml"), "brand");

    assert.deepEqual(
        findDrawableProblems(
            directory,
            new Map([
                ["icon_menu.xml", "menu"],
                ["icon_x.xml", "x"],
            ]),
        ),
        [
            "icon_menu.xml: missing",
            "icon_x.xml: out of date",
            "icon_extra.xml: neither in ANDROID_ICONS nor in HAND_AUTHORED_DRAWABLES",
        ],
    );
});
