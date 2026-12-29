import type { ParamControl } from "@/gen/surface/ParamControl";
import type { WebSearchMode } from "@/gen/wire/WebSearchMode";
import { isModelFeatureKey } from "@/i18n/model-feature-keys";
import type { ModelFeatureKey } from "@/i18n/model-feature-keys";

/** A request parameter whose name and description are localized. */
export type RequestParam = ParamControl & { name: ModelFeatureKey };

/** A per-turn parameter that sends one of its wire values. */
export type ChoiceParam = Extract<RequestParam, { kind: "bool" | "choice" }>;

export function isRequestParam(control: ParamControl): control is RequestParam {
    return isModelFeatureKey(control.name);
}

/** The thinking and service levels the model capsule sets. */
export function pillParams(params: readonly RequestParam[]): ChoiceParam[] {
    return params.filter(
        (param): param is ChoiceParam =>
            param.meta.surface === "pill" &&
            (param.kind === "bool" || param.kind === "choice"),
    );
}

/** The wire value of the first switched-on choice level among `pills`. */
export function pillLevel(pills: readonly ChoiceParam[]): string | undefined {
    const level = pills.find(
        (param): param is Extract<ChoiceParam, { kind: "choice" }> =>
            param.kind === "choice" && param.state.on,
    );
    return level?.state.value;
}

/**
 * The parameters the advanced parameter pane sets: the model's request
 * parameters, and its built-in search options in built-in web search mode.
 */
export function paneParams(
    params: readonly RequestParam[],
    webSearchMode: WebSearchMode,
): RequestParam[] {
    return params.filter(
        ({ meta }) =>
            meta.surface === "params" ||
            (meta.surface === "web" && webSearchMode === "builtin"),
    );
}
