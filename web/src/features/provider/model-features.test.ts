import { describe, expect, it } from "vitest";

import type { ResolvedVendor } from "@/gen/surface/ResolvedVendor";
import type { ParamSpec } from "@/gen/wire/ParamSpec";
import { wireCapabilityItem, wireModel, wireParamItem } from "@/testing/wire";

import {
    capabilityEntries,
    libraryZones,
    parameterEntries,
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
        scope: { case: "vendors", value: ["deepseek"] },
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
        scope: { case: "vendors", value: ["openai"] },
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
    it("splits model capabilities from parameters and request flags for the API format", () => {
        const model = wireModel({
            id: "m1",
            capabilities: ["tools"],
            params: [
                {
                    key: "stream",
                    domain: { kind: "bool", default_value: true },
                },
            ],
        });

        const capabilities = capabilityEntries(
            model,
            "openai-chat-completions",
            capCatalog,
        );
        expect(capabilities).toEqual([
            {
                key: "tools",
                wire: "tools[].function",
                scope: { case: "standard" },
                enabled: true,
            },
        ]);

        const parameters = parameterEntries(
            model,
            "openai-chat-completions",
            capCatalog,
            paramCatalog,
        );
        expect(parameters.map((e) => [e.entryKind, e.key])).toEqual([
            ["param", "reasoning_effort"],
            ["param", "stream"],
            ["flag", "deepseek_web_search"],
        ]);
        const keysFor = (vendor: ResolvedVendor | undefined) =>
            libraryZones(parameters, vendor).map((zone) =>
                zone.map(({ key }) => key),
            );
        expect(keysFor({ case: "known", value: "deepseek" })).toEqual([
            ["deepseek_web_search", "stream"],
            ["reasoning_effort"],
        ]);
        const foreign = [
            ["stream"],
            ["reasoning_effort", "deepseek_web_search"],
        ];
        expect(keysFor({ case: "custom", value: "deepseek-fork" })).toEqual(
            foreign,
        );
        expect(keysFor(undefined)).toEqual(foreign);
    });

    it("toggles capabilities and mounts, reorders, and unmounts parameters cleanly", () => {
        const bare = wireModel({ id: "m1" });
        const withTools = withCapability(
            bare,
            "openai-chat-completions",
            "tools",
            true,
        );
        expect(withTools.capabilities).toEqual(["tools"]);
        const toggledOff = withCapability(
            withTools,
            "openai-chat-completions",
            "tools",
            false,
        );
        expect(toggledOff.capabilities).toEqual([]);

        const streamSpec = paramCatalog[1]?.template;
        const effortSpec = paramCatalog[0]?.template;

        const m1 = withModelParam(
            bare,
            "openai-chat-completions",
            "stream",
            streamSpec,
        );
        const m2 = withModelParam(
            m1,
            "openai-chat-completions",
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
            "reasoning_effort",
            undefined,
        );
        expect(m4.params.map((p) => p.key)).toEqual([
            "stream",
            "unlisted",
            "unlisted_2",
        ]);
    });

    it("ignores catalog capabilities without a localized name", () => {
        const syntheticCap = [
            wireCapabilityItem({
                apiFormat: "openai-chat-completions",
                key: "unlocalized",
                surface: "capability",
                wire: "unlocalized",
            }),
            wireCapabilityItem({
                apiFormat: "openai-chat-completions",
                key: "unlocalized",
                surface: "web",
                wire: "unlocalized",
            }),
        ];
        const bare = wireModel({ id: "m1" });
        expect(
            capabilityEntries(bare, "openai-chat-completions", syntheticCap),
        ).toEqual([]);
        expect(
            parameterEntries(bare, "openai-chat-completions", syntheticCap, []),
        ).toEqual([]);
    });
});
