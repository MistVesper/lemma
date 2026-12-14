import fs from "node:fs";
import path from "node:path";
import { create } from "@bufbuild/protobuf";
import { describe, expect, it } from "vitest";

import {
    ApiFormat,
    BoolDomainSchema,
    CapabilityCatalogItemSchema,
    EnumDomainSchema,
    ModelCapabilitiesSchema,
    ModelSchema,
    ParamCatalogItemSchema,
    ParamSpecSchema,
    ParamSurface,
} from "@/gen/lemma/v1/provider_pb";
import en from "@/i18n/locales/en.json";
import zh from "@/i18n/locales/zh.json";

import {
    basicCapabilityEntries,
    extendedFeatureEntries,
    isModelFeatureKey,
    mountTemplateParam,
    withCapability,
    withModelParam,
} from "./model-features";

const capCatalog = [
    create(CapabilityCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        key: "tools",
        surface: ParamSurface.CAPABILITY,
        wire: "tools[].function",
    }),
    create(CapabilityCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        key: "deepseek_web_search",
        surface: ParamSurface.WEB,
        wire: 'tools[].type: "deepseek_web_search"',
        vendors: ["deepseek"],
    }),
    create(CapabilityCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        key: "unknown_future_cap",
        surface: ParamSurface.CAPABILITY,
        wire: "future",
    }),
];

const paramCatalog = [
    create(ParamCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        surface: ParamSurface.PILL,
        wire: "reasoning_effort",
        vendors: ["openai"],
        template: create(ParamSpecSchema, {
            key: "reasoning_effort",
            domain: {
                case: "choice",
                value: create(EnumDomainSchema, {
                    values: ["low", "medium", "high"],
                }),
            },
        }),
    }),
    create(ParamCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        surface: ParamSurface.PARAMS,
        wire: "stream",
        template: create(ParamSpecSchema, {
            key: "stream",
            domain: {
                case: "flag",
                value: create(BoolDomainSchema, { defaultValue: true }),
            },
        }),
    }),
    create(ParamCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        surface: ParamSurface.PARAMS,
        wire: "empty_template",
    }),
];

describe("Rust catalog i18n parity", () => {
    it("provides bilingual modelFeature entries for every Rust ParamKey and CapabilityCatalogEntry", () => {
        const repoRoot = path.resolve(import.meta.dirname, "../../../..");
        const paramKeyRs = fs.readFileSync(
            path.join(repoRoot, "crates/lemma-core/src/param_key.rs"),
            "utf8",
        );
        const capRs = fs.readFileSync(
            path.join(
                repoRoot,
                "crates/lemma-core/src/param_catalog_data/capabilities.rs",
            ),
            "utf8",
        );
        const paramKeys = Array.from(
            paramKeyRs.matchAll(/=>\s*"([a-z_]+)"/gu),
            (m) => m[1]!,
        );
        const capKeys = Array.from(
            capRs.matchAll(/cap\(\s*\w+,\s*"([a-z_]+)"/gu),
            (m) => m[1]!,
        );
        const allKeys = new Set([...paramKeys, ...capKeys]);
        expect(allKeys.size).toBeGreaterThanOrEqual(56);
        for (const key of allKeys) {
            expect(isModelFeatureKey(key), `missing en key: ${key}`).toBe(true);
            expect(
                Object.hasOwn(zh.modelFeature, key),
                `missing zh key: ${key}`,
            ).toBe(true);
            expect(Object.keys(en.modelFeature)).toContain(key);
        }
    });
});

describe("model-features", () => {
    it("projects basic capabilities, web capabilities, and parameter entries for the API format", () => {
        const model = create(ModelSchema, {
            id: "m1",
            capabilities: create(ModelCapabilitiesSchema, { tools: true }),
            params: [
                create(ParamSpecSchema, {
                    key: "stream",
                    domain: {
                        case: "flag",
                        value: create(BoolDomainSchema, { defaultValue: true }),
                    },
                }),
            ],
        });

        const basic = basicCapabilityEntries(
            model,
            ApiFormat.OPENAI,
            capCatalog,
        );
        expect(basic).toEqual([
            {
                key: "tools",
                wire: "tools[].function",
                vendors: [],
                enabled: true,
            },
        ]);

        const extended = extendedFeatureEntries(
            model,
            ApiFormat.OPENAI,
            capCatalog,
            paramCatalog,
        );
        expect(extended.map((e) => [e.entryKind, e.key])).toEqual([
            ["webCapability", "deepseek_web_search"],
            ["param", "reasoning_effort"],
            ["param", "stream"],
        ]);
    });

    it("toggles capabilities and mounts, reorders, and unmounts parameters cleanly", () => {
        const bare = create(ModelSchema, { id: "m1" });
        const withTools = withCapability(bare, "tools", true);
        expect(withTools.capabilities?.tools).toBe(true);
        expect(withCapability(withTools, "unknown", true)).toBe(withTools);
        const toggledOff = withCapability(withTools, "tools", false);
        expect(toggledOff.capabilities?.tools).toBe(false);

        const streamSpec = mountTemplateParam(paramCatalog[1]!);
        const effortSpec = mountTemplateParam(paramCatalog[0]!);
        expect(mountTemplateParam(paramCatalog[2]!).key).toBe("");

        const m1 = withModelParam(
            bare,
            ApiFormat.OPENAI,
            paramCatalog,
            "stream",
            streamSpec,
        );
        const m2 = withModelParam(
            m1,
            ApiFormat.OPENAI,
            paramCatalog,
            "reasoning_effort",
            effortSpec,
        );
        const customSpec = create(ParamSpecSchema, { key: "unlisted" });
        const m3 = withModelParam(
            m2,
            ApiFormat.OPENAI,
            paramCatalog,
            "unlisted",
            customSpec,
        );
        const customSpec2 = create(ParamSpecSchema, { key: "unlisted_2" });
        const m3b = withModelParam(
            m3,
            ApiFormat.OPENAI,
            paramCatalog,
            "unlisted_2",
            customSpec2,
        );
        expect(m3b.params.map((p) => p.key)).toEqual([
            "reasoning_effort",
            "stream",
            "unlisted",
            "unlisted_2",
        ]);

        const m4 = withModelParam(
            m3b,
            ApiFormat.OPENAI,
            paramCatalog,
            "reasoning_effort",
            undefined,
        );
        expect(m4.params.map((p) => p.key)).toEqual([
            "stream",
            "unlisted",
            "unlisted_2",
        ]);
    });

    it("ignores unmapped localized keys cleanly when capability field lookup misses", () => {
        const syntheticCap = [
            create(CapabilityCatalogItemSchema, {
                apiFormat: ApiFormat.OPENAI,
                key: "temperature",
                surface: ParamSurface.CAPABILITY,
                wire: "temperature",
            }),
            create(CapabilityCatalogItemSchema, {
                apiFormat: ApiFormat.OPENAI,
                key: "temperature",
                surface: ParamSurface.WEB,
                wire: "temperature",
            }),
        ];
        const bare = create(ModelSchema, { id: "m1" });
        expect(
            basicCapabilityEntries(bare, ApiFormat.OPENAI, syntheticCap),
        ).toEqual([]);
        expect(
            extendedFeatureEntries(bare, ApiFormat.OPENAI, syntheticCap, []),
        ).toEqual([]);
    });
});
