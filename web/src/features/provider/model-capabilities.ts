import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import { offersBuiltinWebSearch } from "@/surface/surface";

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

/**
 * The capabilities `model` declares, plus reasoning from parameters
 * `paramCatalog` marks as reasoning ones and the web search its vendor offers
 * under `apiFormat`.
 */
export function modelCapabilities(
    model: Pick<Model, "capabilities" | "params">,
    apiFormat: ApiFormat,
    paramCatalog: readonly ParamCatalogItem[],
): ModelCapability[] {
    const { capabilities, params } = model;
    const has: Record<ModelCapability, boolean> = {
        image: capabilities.image_input,
        audio: capabilities.audio_input,
        video: capabilities.video_input,
        file: capabilities.file_input,
        tools: capabilities.tools,
        reasoning: paramCatalog.some(
            ({ reasoning, template }) =>
                reasoning && params.some(({ key }) => key === template.key),
        ),
        web: offersBuiltinWebSearch(apiFormat, capabilities, params),
    };
    return CAPABILITY_ORDER.filter((capability) => has[capability]);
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
