import type { RequestParam } from "@/features/provider";
import { WebSearchMode } from "@/gen/lemma/v1/agent_pb";
import { ParamSurface } from "@/gen/lemma/v1/provider_pb";

/** A per-turn parameter that sends one of its wire values. */
export type ChoiceParam = Extract<RequestParam, { kind: "bool" | "choice" }>;

/** The thinking and service levels the model capsule sets. */
export function pillParams(params: readonly RequestParam[]): ChoiceParam[] {
    return params.filter(
        (param): param is ChoiceParam =>
            param.meta.surface === ParamSurface.PILL &&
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
            meta.surface === ParamSurface.PARAMS ||
            (meta.surface === ParamSurface.WEB &&
                webSearchMode === WebSearchMode.BUILTIN),
    );
}
