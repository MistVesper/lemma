import assert from "node:assert/strict";
import test from "node:test";

import { readI18nSource } from "./read-i18n.ts";

interface InvalidCase {
    name: string;
    source: unknown;
    error: string;
}

const invalidCases: InvalidCase[] = [
    {
        name: "rejects a scalar source",
        source: "message",
        error: "fixture.yaml: <root>: must contain a message tree",
    },
    {
        name: "rejects a scalar group child",
        source: { common: { save: "Save" } },
        error: "fixture.yaml: common.save: must be a group or message entry",
    },
    {
        name: "rejects an unknown entry key",
        source: { common: { save: { en: "Save", zh: "保存", id: "save" } } },
        error: "fixture.yaml: common.save.id: is not a valid entry key",
    },
    {
        name: "rejects a missing English message",
        source: { common: { save: { zh: "保存" } } },
        error: "fixture.yaml: common.save.en: is required",
    },
    {
        name: "rejects a missing Chinese message",
        source: { common: { save: { en: "Save" } } },
        error: "fixture.yaml: common.save.zh: is required",
    },
    {
        name: "rejects non-map params",
        source: { common: { save: { en: "Save", zh: "保存", params: [] } } },
        error: "fixture.yaml: common.save.params: must be a map",
    },
    {
        name: "rejects an unknown parameter type",
        source: {
            common: {
                save: {
                    en: "Save {name}",
                    zh: "保存 {name}",
                    params: { name: "text" },
                },
            },
        },
        error: "fixture.yaml: common.save.params.name: has an invalid type",
    },
    {
        name: "rejects a non-string plural selector",
        source: {
            common: {
                item: {
                    en: { one: "One", other: "Many" },
                    zh: { other: "多个" },
                    plural: 1,
                    params: { count: "number" },
                },
            },
        },
        error: "fixture.yaml: common.item.plural: must name a parameter",
    },
    {
        name: "rejects a plural selector that is not a declared number",
        source: {
            common: {
                item: {
                    en: { one: "One {count}", other: "Many {count}" },
                    zh: { other: "{count} 个" },
                    plural: "count",
                    params: { count: "string" },
                },
            },
        },
        error: "fixture.yaml: common.item.plural: must name a declared number parameter",
    },
    {
        name: "rejects a non-list platform field",
        source: {
            common: { save: { en: "Save", zh: "保存", platforms: "web" } },
        },
        error: "fixture.yaml: common.save.platforms: must be a list",
    },
    {
        name: "rejects an unknown platform",
        source: {
            common: { save: { en: "Save", zh: "保存", platforms: ["ios"] } },
        },
        error: "fixture.yaml: common.save.platforms: has an invalid platform",
    },
    {
        name: "rejects desktop as an unknown platform",
        source: {
            common: {
                save: { en: "Save", zh: "保存", platforms: ["desktop"] },
            },
        },
        error: "fixture.yaml: common.save.platforms: has an invalid platform",
    },
    {
        name: "rejects an empty platform list",
        source: { common: { save: { en: "Save", zh: "保存", platforms: [] } } },
        error: "fixture.yaml: common.save.platforms: must name a platform",
    },
    {
        name: "rejects a repeated platform",
        source: {
            common: {
                save: {
                    en: "Save",
                    zh: "保存",
                    platforms: ["web", "web"],
                    gap: 232,
                },
            },
        },
        error: "fixture.yaml: common.save.platforms: lists web twice",
    },
    {
        name: "rejects a single platform without an attribution",
        source: {
            common: { save: { en: "Save", zh: "保存", platforms: ["web"] } },
        },
        error: "fixture.yaml: common.save: covers one platform and needs gap or surface",
    },
    {
        name: "rejects a single platform with two attributions",
        source: {
            common: {
                save: {
                    en: "Save",
                    zh: "保存",
                    platforms: ["web"],
                    gap: 232,
                    surface: "desktop-shell",
                },
            },
        },
        error: "fixture.yaml: common.save: covers one platform and needs gap or surface",
    },
    {
        name: "rejects a gap on both platforms",
        source: {
            common: {
                save: {
                    en: "Save",
                    zh: "保存",
                    platforms: ["web", "android"],
                    gap: 232,
                },
            },
        },
        error: "fixture.yaml: common.save: covers both platforms; remove gap and surface",
    },
    {
        name: "rejects a surface on omitted platforms",
        source: {
            common: {
                save: { en: "Save", zh: "保存", surface: "desktop-shell" },
            },
        },
        error: "fixture.yaml: common.save: covers both platforms; remove gap and surface",
    },
    {
        name: "rejects a gap of zero",
        source: {
            common: {
                save: { en: "Save", zh: "保存", platforms: ["web"], gap: 0 },
            },
        },
        error: "fixture.yaml: common.save.gap: must be an issue number",
    },
    {
        name: "rejects a fractional gap",
        source: {
            common: {
                save: { en: "Save", zh: "保存", platforms: ["web"], gap: 1.5 },
            },
        },
        error: "fixture.yaml: common.save.gap: must be an issue number",
    },
    {
        name: "rejects a textual gap",
        source: {
            common: {
                save: {
                    en: "Save",
                    zh: "保存",
                    platforms: ["web"],
                    gap: "232",
                },
            },
        },
        error: "fixture.yaml: common.save.gap: must be an issue number",
    },
    {
        name: "rejects an unknown surface",
        source: {
            common: {
                save: {
                    en: "Save",
                    zh: "保存",
                    platforms: ["android"],
                    surface: "tablet",
                },
            },
        },
        error: "fixture.yaml: common.save.surface: must be one of desktop-shell, mobile-shell, pointer-keyboard, touch-gesture, session-grouping",
    },
    {
        name: "rejects non-string text without a plural selector",
        source: { common: { save: { en: { other: "Save" }, zh: "保存" } } },
        error: "fixture.yaml: common.save.en: must be a string",
    },
    {
        name: "rejects non-map plural text",
        source: {
            common: {
                item: {
                    en: "One {count}",
                    zh: { other: "{count} 个" },
                    plural: "count",
                    params: { count: "number" },
                },
            },
        },
        error: "fixture.yaml: common.item.en: must contain plural forms",
    },
    {
        name: "requires the English one plural form",
        source: {
            common: {
                item: {
                    en: { other: "{count} items" },
                    zh: { other: "{count} 个" },
                    plural: "count",
                    params: { count: "number" },
                },
            },
        },
        error: "fixture.yaml: common.item.en.one: plural form is required",
    },
    {
        name: "requires the English other plural form",
        source: {
            common: {
                item: {
                    en: { one: "{count} item" },
                    zh: { other: "{count} 个" },
                    plural: "count",
                    params: { count: "number" },
                },
            },
        },
        error: "fixture.yaml: common.item.en.other: plural form is required",
    },
    {
        name: "requires the Chinese other plural form",
        source: {
            common: {
                item: {
                    en: { one: "{count} item", other: "{count} items" },
                    zh: {},
                    plural: "count",
                    params: { count: "number" },
                },
            },
        },
        error: "fixture.yaml: common.item.zh.other: plural form is required",
    },
    {
        name: "rejects a non-string plural form",
        source: {
            common: {
                item: {
                    en: { one: 1, other: "{count} items" },
                    zh: { other: "{count} 个" },
                    plural: "count",
                    params: { count: "number" },
                },
            },
        },
        error: "fixture.yaml: common.item.en.one: must be a string",
    },
    {
        name: "rejects an undeclared placeholder",
        source: {
            common: {
                save: { en: "Save {name}", zh: "保存 {name}", params: {} },
            },
        },
        error: "fixture.yaml: common.save.en.other: uses undeclared parameter {name}",
    },
    {
        name: "rejects a declared parameter unused by English other text",
        source: {
            common: {
                save: {
                    en: "Save",
                    zh: "保存 {name}",
                    params: { name: "string" },
                },
            },
        },
        error: "fixture.yaml: common.save.en.other: does not use declared parameter {name}",
    },
    {
        name: "rejects a declared parameter unused by Chinese other text",
        source: {
            common: {
                save: {
                    en: "Save {name}",
                    zh: "保存",
                    params: { name: "string" },
                },
            },
        },
        error: "fixture.yaml: common.save.zh.other: does not use declared parameter {name}",
    },
];

for (const { name, source, error } of invalidCases) {
    void test(name, () => {
        assert.throws(() => readI18nSource(source, "fixture.yaml"), {
            message: error,
        });
    });
}

void test("defaults omitted platforms to web and android", () => {
    const entries = readI18nSource(
        { common: { save: { en: "Save", zh: "保存" } } },
        "fixture.yaml",
    );
    assert.deepEqual(
        entries.map((entry) => entry.platforms),
        [["web", "android"]],
    );
});

void test("reads the gap or surface of a single-platform entry", () => {
    const text = { en: "Save", zh: "保存" };
    const entries = readI18nSource(
        {
            common: {
                save: { ...text, platforms: ["web"], gap: 232 },
                back: {
                    ...text,
                    platforms: ["android"],
                    surface: "mobile-shell",
                },
            },
        },
        "fixture.yaml",
    );
    assert.deepEqual(
        entries.map((entry) => entry.attribution),
        [
            { kind: "gap", issue: 232 },
            { kind: "surface", surface: "mobile-shell" },
        ],
    );
});
