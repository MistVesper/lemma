import { create } from "@bufbuild/protobuf";

import { buildRequestOptions, requestParams } from "@/features/provider";
import type {
    ModelProviderGroup,
    ParamState,
    RequestParam,
} from "@/features/provider";
import { RequestOptionsSchema } from "@/gen/lemma/v1/agent_pb";
import type { WebSearchMode } from "@/gen/lemma/v1/agent_pb";
import { useStoredValue } from "@/store/useStoredValue";

import {
    hasBuiltinWebSearch,
    pinModelRequest,
    requestModelKey,
    SESSION_REQUEST_CODEC,
    sessionRequestKey,
    webSearchModeFor,
} from "./session-request";
import type { TurnTarget } from "./turn-target";
import type { ModelSelection } from "./useModelSelection";

/**
 * The stored request choices of one session for the selected `model`, and the
 * target of each turn the session sends.
 */
export function useSessionRequest(
    sessionKey: string,
    providers: ModelProviderGroup[],
    model: ModelSelection | null,
): {
    params: RequestParam[];
    webSearchMode: WebSearchMode;
    builtinWebSearch: boolean;
    setParam: (name: string, state: ParamState) => void;
    setWebSearchMode: (mode: WebSearchMode) => void;
    turnTarget: (selection: ModelSelection) => TurnTarget;
} {
    const [stored, setStored] = useStoredValue(
        sessionRequestKey(sessionKey),
        SESSION_REQUEST_CODEC,
    );
    const featuresOf = ({ providerId, model: id }: ModelSelection) =>
        providers
            .find((provider) => provider.id === providerId)
            ?.models.find((candidate) => candidate.id === id)?.features;
    const features = model === null ? undefined : featuresOf(model);
    const modelKey =
        model === null
            ? undefined
            : requestModelKey(model.providerId, model.model);

    /**
     * The target of a turn on `selection`, pinning the session's effective
     * choices for that model; a model missing from the provider list sends
     * empty options, which keep its defaults.
     */
    const turnTarget = (selection: ModelSelection): TurnTarget => {
        const target = featuresOf(selection);
        const key = requestModelKey(selection.providerId, selection.model);
        const webSearchMode = webSearchModeFor(stored.webSearchMode, target);
        const base = {
            providerId: selection.providerId,
            model: selection.model,
            webSearchMode,
        };
        if (target === undefined) {
            return { ...base, options: create(RequestOptionsSchema) };
        }
        const params = requestParams(target, stored.params[key] ?? {});
        setStored(pinModelRequest(stored, key, params, webSearchMode));
        return {
            ...base,
            options: buildRequestOptions(target, params, webSearchMode),
        };
    };

    return {
        params:
            features === undefined || modelKey === undefined
                ? []
                : requestParams(features, stored.params[modelKey] ?? {}),
        webSearchMode: webSearchModeFor(stored.webSearchMode, features),
        builtinWebSearch: hasBuiltinWebSearch(features),
        setParam: (name, state) => {
            if (modelKey !== undefined) {
                setStored({
                    ...stored,
                    params: {
                        ...stored.params,
                        [modelKey]: {
                            ...stored.params[modelKey],
                            [name]: state,
                        },
                    },
                });
            }
        },
        setWebSearchMode: (mode) =>
            setStored({ ...stored, webSearchMode: mode }),
        turnTarget,
    };
}
