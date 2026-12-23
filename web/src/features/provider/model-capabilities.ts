import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";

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
 * The capabilities a model's declared capabilities give it, plus reasoning and
 * web search from parameters `paramCatalog` marks as reasoning or web ones.
 */
export function modelCapabilities(
    model: Pick<Model, "capabilities" | "params">,
    paramCatalog: readonly ParamCatalogItem[],
): ModelCapability[] {
    const caps = model.capabilities;
    const mounted = new Set(model.params.map((param) => param.key));
    const mountsParam = (matches: (item: ParamCatalogItem) => boolean) =>
        paramCatalog.some(
            (item) => mounted.has(item.template.key) && matches(item),
        );
    const found = new Set<ModelCapability>();
    if (caps.image_input) {
        found.add("image");
    }
    if (caps.audio_input) {
        found.add("audio");
    }
    if (caps.video_input) {
        found.add("video");
    }
    if (caps.file_input) {
        found.add("file");
    }
    if (caps.tools) {
        found.add("tools");
    }
    if (mountsParam((item) => item.reasoning)) {
        found.add("reasoning");
    }
    if (
        caps.deepseek_web_search ||
        caps.glm_web_search ||
        caps.google_search ||
        caps.url_context ||
        mountsParam((item) => item.surface === "web")
    ) {
        found.add("web");
    }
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
