import { create } from "@bufbuild/protobuf";

import { buildRequestParams, requestParams } from "@/features/provider";
import type {
    ModelProviderGroup,
    ParamCatalogItem,
    ParamState,
    RequestParam,
} from "@/features/provider";
import { RequestParamsSchema } from "@/gen/lemma/v1/agent_pb";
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
    providers: readonly ModelProviderGroup[],
    paramCatalog: readonly ParamCatalogItem[],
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
    const lookup = ({ providerId, model: id }: ModelSelection) => {
        const provider = providers.find((item) => item.id === providerId);
        const found = provider?.models.find((candidate) => candidate.id === id);
        return provider === undefined || found === undefined
            ? undefined
            : { provider, model: found };
    };
    const selected = model === null ? undefined : lookup(model);
    const modelKey =
        model === null
            ? undefined
            : requestModelKey(model.providerId, model.model);

    const turnTarget = (selection: ModelSelection): TurnTarget => {
        const target = lookup(selection);
        const key = requestModelKey(selection.providerId, selection.model);
        const webSearchMode = webSearchModeFor(
            stored.webSearchMode,
            target?.model,
            paramCatalog,
        );
        const base = {
            providerId: selection.providerId,
            model: selection.model,
            webSearchMode,
        };
        if (target === undefined) {
            return { ...base, params: create(RequestParamsSchema) };
        }
        const params = requestParams(
            target.model,
            target.provider.apiFormat,
            paramCatalog,
            stored.params[key] ?? {},
        );
        setStored(pinModelRequest(stored, key, params, webSearchMode));
        return { ...base, params: buildRequestParams(params, webSearchMode) };
    };

    return {
        params:
            selected === undefined || modelKey === undefined
                ? []
                : requestParams(
                      selected.model,
                      selected.provider.apiFormat,
                      paramCatalog,
                      stored.params[modelKey] ?? {},
                  ),
        webSearchMode: webSearchModeFor(
            stored.webSearchMode,
            selected?.model,
            paramCatalog,
        ),
        builtinWebSearch: hasBuiltinWebSearch(selected?.model, paramCatalog),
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
