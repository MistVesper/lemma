import { featureEntries } from "./model-features";
import type { FeatureName } from "./model-features";
import type { ModelFeatures } from "./store";

/** A capability badge shown on a model row. */
export type ModelCapability =
    | "image"
    | "audio"
    | "video"
    | "file"
    | "tools"
    | "reasoning"
    | "web";

const CAPABILITY_ORDER: readonly ModelCapability[] = [
    "image",
    "audio",
    "video",
    "file",
    "tools",
    "reasoning",
    "web",
];

const FEATURE_CAPABILITIES: Partial<Record<FeatureName, ModelCapability>> = {
    imageInput: "image",
    audioInput: "audio",
    videoInput: "video",
    fileInput: "file",
    tools: "tools",
    reasoningEffort: "reasoning",
    thinking: "reasoning",
    enableThinking: "reasoning",
    effort: "reasoning",
    thinkingLevel: "reasoning",
    thinkingBudget: "reasoning",
    thinkingBudgetTokens: "reasoning",
};

/** The capabilities a model's mounted features give it, in display order. */
export function modelCapabilities(features: ModelFeatures): ModelCapability[] {
    const found = new Set(
        featureEntries(features)
            .filter(({ config }) => config !== undefined)
            .map(({ name, spec }) =>
                spec.surface === "web" ? "web" : FEATURE_CAPABILITIES[name],
            ),
    );
    return CAPABILITY_ORDER.filter((capability) => found.has(capability));
}

/**
 * A compact token count such as `200K` or `1M`, in binary units when the count
 * is a multiple of 1024 but not of 1000 (`131072` is `128K`).
 */
export function formatContextWindow(tokens: number): string {
    const base = tokens % 1000 !== 0 && tokens % 1024 === 0 ? 1024 : 1000;
    const [value, unit] =
        tokens >= base * base
            ? [tokens / (base * base), "M"]
            : [tokens / base, "K"];
    return `${Number(value.toFixed(1))}${unit}`;
}
