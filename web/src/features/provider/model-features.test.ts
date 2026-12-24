import { describe, expect, it } from "vitest";

import type { ParamSpec } from "@/gen/wire/ParamSpec";
import {
    wireCapabilities,
    wireCapabilityItem,
    wireModel,
    wireParamItem,
} from "@/testing/wire";

import {
    basicCapabilityEntries,
    extendedFeatureEntries,
    withCapability,
    withModelParam,
} from "./model-features";

const capCatalog = [
    wireCapabilityItem({
        apiFormat: "openai-chat-completions",
        key: "tools",
        surface: "capability",
        wire: "tools[].function",
    }),
    wireCapabilityItem({
        apiFormat: "openai-chat-completions",
        key: "deepseek_web_search",
        surface: "web",
        wire: 'tools[].type: "deepseek_web_search"',
        vendors: ["deepseek"],
    }),
    wireCapabilityItem({
        apiFormat: "openai-chat-completions",
        key: "unknown_future_cap",
        surface: "capability",
        wire: "future",
    }),
];

const paramCatalog = [
    wireParamItem({
        apiFormat: "openai-chat-completions",
        surface: "pill",
        wire: "reasoning_effort",
        vendors: ["openai"],
        template: {
            key: "reasoning_effort",
            domain: { kind: "enum", values: ["low", "medium", "high"] },
        },
    }),
    wireParamItem({
        apiFormat: "openai-chat-completions",
        surface: "params",
        wire: "stream",
        template: {
            key: "stream",
            domain: { kind: "bool", default_value: true },
        },
    }),
];

describe("model-features", () => {
    it("projects basic capabilities, web capabilities, and parameter entries for the API format", () => {
        const model = wireModel({
            id: "m1",
            capabilities: wireCapabilities({ tools: true }),
            params: [
                {
                    key: "stream",
                    domain: { kind: "bool", default_value: true },
                },
            ],
        });

        const basic = basicCapabilityEntries(
            model,
            "openai-chat-completions",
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
            "openai-chat-completions",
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
        const bare = wireModel({ id: "m1" });
        const withTools = withCapability(bare, "tools", true);
        expect(withTools.capabilities.tools).toBe(true);
        const toggledOff = withCapability(withTools, "tools", false);
        expect(toggledOff.capabilities.tools).toBe(false);

        const streamSpec = paramCatalog[1]?.template;
        const effortSpec = paramCatalog[0]?.template;

        const m1 = withModelParam(
            bare,
            "openai-chat-completions",
            paramCatalog,
            "stream",
            streamSpec,
        );
        const m2 = withModelParam(
            m1,
            "openai-chat-completions",
            paramCatalog,
            "reasoning_effort",
            effortSpec,
        );
        const customSpec: ParamSpec = {
            key: "unlisted",
            domain: { kind: "bool" },
        };
        const m3 = withModelParam(
            m2,
            "openai-chat-completions",
            paramCatalog,
            "unlisted",
            customSpec,
        );
        const customSpec2: ParamSpec = {
            key: "unlisted_2",
            domain: { kind: "bool" },
        };
        const m3b = withModelParam(
            m3,
            "openai-chat-completions",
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
            "openai-chat-completions",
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

    it("ignores catalog capabilities the model does not have", () => {
        const syntheticCap = [
            wireCapabilityItem({
                apiFormat: "openai-chat-completions",
                key: "temperature",
                surface: "capability",
                wire: "temperature",
            }),
            wireCapabilityItem({
                apiFormat: "openai-chat-completions",
                key: "temperature",
                surface: "web",
                wire: "temperature",
            }),
        ];
        const bare = wireModel({ id: "m1" });
        expect(
            basicCapabilityEntries(
                bare,
                "openai-chat-completions",
                syntheticCap,
            ),
        ).toEqual([]);
        expect(
            extendedFeatureEntries(
                bare,
                "openai-chat-completions",
                syntheticCap,
                [],
            ),
        ).toEqual([]);
    });
});
