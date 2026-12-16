import { ParamSurface } from "@/gen/lemma/v1/provider_pb";
import type { Model, ParamCatalogItem } from "@/gen/lemma/v1/provider_pb";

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
            (item) =>
                item.template !== undefined &&
                mounted.has(item.template.key) &&
                matches(item),
        );
    const found = new Set<ModelCapability>();
    if (caps?.imageInput === true) {
        found.add("image");
    }
    if (caps?.audioInput === true) {
        found.add("audio");
    }
    if (caps?.videoInput === true) {
        found.add("video");
    }
    if (caps?.fileInput === true) {
        found.add("file");
    }
    if (caps?.tools === true) {
        found.add("tools");
    }
    if (mountsParam((item) => item.reasoning)) {
        found.add("reasoning");
    }
    if (
        caps?.deepseekWebSearch === true ||
        caps?.glmWebSearch === true ||
        caps?.googleSearch === true ||
        caps?.urlContext === true ||
        mountsParam((item) => item.surface === ParamSurface.WEB)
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
