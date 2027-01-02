import type { ModelCapabilityBadge } from "@/gen/surface/ModelCapabilityBadge";
import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { Model } from "@/gen/wire/Model";
import { modelCapabilityBadges } from "@/surface/surface";

/** A capability badge shown on a model row. */
export type ModelCapability = ModelCapabilityBadge;

/**
 * The capabilities `model` declares, plus reasoning from parameters the catalog
 * marks as reasoning ones and the web search its vendor offers under
 * `apiFormat`.
 */
export function modelCapabilities(
    model: Pick<Model, "capabilities" | "params">,
    apiFormat: ApiFormat,
): ModelCapability[] {
    return modelCapabilityBadges(apiFormat, model.capabilities, model.params);
}

/**
 * A compact token count such as `200K` or `1M`, in binary units when the count
 * is a multiple of 1024 but not of 1000 (`131072` is `128K`), and in full below 1000.
 */
export function formatContextWindow(tokens: number): string {
    if (tokens < 1000) {
        return String(tokens);
    }
    const base = tokens % 1000 !== 0 && tokens % 1024 === 0 ? 1024 : 1000;
    const [value, unit] =
        tokens >= base * base
            ? [tokens / (base * base), "M"]
            : [tokens / base, "K"];
    return `${Number(value.toFixed(1))}${unit}`;
}
