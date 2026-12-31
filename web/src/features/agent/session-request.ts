import type { ParamControl } from "@/gen/surface/ParamControl";
import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { ParamState } from "@/gen/wire/ParamState";
import type { SessionSettings } from "@/gen/wire/SessionSettings";
import type { WebSearchMode } from "@/gen/wire/WebSearchMode";

/** Empty per-session settings with no chosen model, mode, or parameters. */
export const EMPTY_SESSION_SETTINGS: SessionSettings = { params: {} };

/** Key of one model's parameters within a session's request settings. */
export function requestModelKey({ endpointId, model }: ModelChoice): string {
    return `${endpointId}/${model}`;
}

/**
 * Whether `settings` carries neither a chosen model, a chosen web search mode,
 * nor any parameter states.
 */
export function isEmptySessionSettings(settings: SessionSettings): boolean {
    return (
        settings.model === undefined &&
        settings.webSearchMode === undefined &&
        Object.values(settings.params).every(
            (states) => Object.keys(states).length === 0,
        )
    );
}

/**
 * `settings` with the model `choice` of a turn and its parameter states pinned,
 * and the web search mode of that turn when the session has not chosen one, so
 * later changes to the defaults leave the session as it was.
 */
export function pinModelRequest(
    settings: SessionSettings,
    choice: ModelChoice,
    params: readonly Pick<ParamControl, "name" | "state">[],
    webSearchMode: WebSearchMode,
): SessionSettings {
    const pinnedModel = Object.fromEntries(
        params.map(({ name, state }) => [name, state]),
    );
    const nextParams = { ...settings.params };
    if (Object.keys(pinnedModel).length > 0) {
        nextParams[requestModelKey(choice)] = pinnedModel;
    }
    return {
        model: choice,
        webSearchMode: settings.webSearchMode ?? webSearchMode,
        params: nextParams,
    };
}

/** `settings` with its selected model set to `model`. */
export function withSessionModel(
    settings: SessionSettings,
    model: ModelChoice,
): SessionSettings {
    return { ...settings, model };
}

/** `settings` with one parameter state updated for `modelKey`. */
export function withModelParamState(
    settings: SessionSettings,
    modelKey: string,
    name: string,
    state: ParamState,
): SessionSettings {
    return {
        ...settings,
        params: {
            ...settings.params,
            [modelKey]: { ...settings.params[modelKey], [name]: state },
        },
    };
}

/** `settings` with its web search mode set to `webSearchMode`. */
export function withWebSearchMode(
    settings: SessionSettings,
    webSearchMode: WebSearchMode,
): SessionSettings {
    return { ...settings, webSearchMode };
}

/** `map` with `settings` under `key`, or without `key` when `settings` is empty. */
export function withSessionSettings(
    map: Record<string, SessionSettings>,
    key: string,
    settings: SessionSettings,
): Record<string, SessionSettings> {
    if (!isEmptySessionSettings(settings)) {
        return { ...map, [key]: settings };
    }
    const { [key]: _removed, ...rest } = map;
    return key in map ? rest : map;
}

/** Structural equality of two normalized `SessionSettings` values. */
export function sessionSettingsEqual(
    left: SessionSettings,
    right: SessionSettings,
): boolean {
    if (
        left.webSearchMode !== right.webSearchMode ||
        left.model?.endpointId !== right.model?.endpointId ||
        left.model?.model !== right.model?.model
    ) {
        return false;
    }
    return canonicalParams(left.params) === canonicalParams(right.params);
}

function canonicalParams(params: SessionSettings["params"]): string {
    const models = Object.entries(params)
        .filter(([, states]) => Object.keys(states).length > 0)
        .toSorted(([a], [b]) => a.localeCompare(b))
        .map(([model, states]) => [
            model,
            Object.entries(states).toSorted(([a], [b]) => a.localeCompare(b)),
        ]);
    return JSON.stringify(models);
}
