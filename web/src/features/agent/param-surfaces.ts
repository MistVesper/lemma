import type { RequestParam } from "@/features/provider";
import { WebSearchMode } from "@/gen/lemma/v1/agent_pb";

/** A per-turn parameter that sends one of its wire values. */
export type ChoiceParam = Extract<RequestParam, { kind: "bool" | "choice" }>;

/** The thinking and service levels the model capsule sets. */
export function pillParams(params: RequestParam[]): ChoiceParam[] {
    return params.filter(
        (param): param is ChoiceParam =>
            param.spec.surface === "pill" &&
            (param.kind === "bool" || param.kind === "choice"),
    );
}

/** The wire value of the first switched-on level among `pills`. */
export function pillLevel(pills: ChoiceParam[]): string | undefined {
    const level = pills.find(
        (param): param is Extract<ChoiceParam, { kind: "choice" }> =>
            param.kind === "choice" && param.state.on,
    );
    return level?.config.choices.find(
        ([value]) => value === level.state.value,
    )?.[1];
}

/**
 * The parameters the advanced parameter pane sets: the model's request
 * parameters, and its built-in search options in built-in web search mode.
 */
export function paneParams(
    params: RequestParam[],
    webSearchMode: WebSearchMode,
): RequestParam[] {
    return params.filter(
        ({ spec }) =>
            spec.surface === "params" ||
            (spec.surface === "web" && webSearchMode === WebSearchMode.BUILTIN),
    );
}
