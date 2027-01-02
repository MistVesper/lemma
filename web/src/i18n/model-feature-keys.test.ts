import { expect, it } from "vitest";

import { i18n } from ".";
import { isModelFeatureKey, wireOptions } from "./model-feature-keys";

const labelsIn = (language: string, paramKey: string, values: string[]) =>
    wireOptions(i18n.getFixedT(language), paramKey, values).map(
        ({ label }) => label,
    );

it("names options in any case and lets a parameter override a shared name", () => {
    expect(labelsIn("zh", "thinking_level", ["LOW", "XHIGH"])).toEqual([
        "低",
        "超高",
    ]);
    expect(labelsIn("zh", "tool_choice", ["none", "auto"])).toEqual([
        "禁用",
        "自动",
    ]);
    expect(labelsIn("en", "reasoning_effort", ["none"])).toEqual(["Off"]);
    expect(labelsIn("en", "verbosity", ["none"])).toEqual(["None"]);
});

it("keeps the wire text of a value without a name", () => {
    expect(labelsIn("en", "reasoning_effort", ["ultra"])).toEqual(["ultra"]);
});

it("names booleans and keeps their values", () => {
    expect(wireOptions(i18n.getFixedT("en"), "store", [true, false])).toEqual([
        { value: true, wire: "true", label: "On" },
        { value: false, wire: "false", label: "Off" },
    ]);
});

it("does not take the option table for a feature", () => {
    expect(isModelFeatureKey("tools")).toBe(true);
    expect(isModelFeatureKey("option")).toBe(false);
});
