import type { ModelChoice } from "@/gen/surface/ModelChoice";
import type { ParamState } from "@/gen/surface/ParamState";
import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { Provider } from "@/gen/wire/Provider";
import type { WebSearchMode } from "@/gen/wire/WebSearchMode";
import { useStoredValue } from "@/store/useStoredValue";
import {
    offersBuiltinWebSearch,
    paramControls,
    turnParams,
    webSearchModeFor,
} from "@/surface/surface";

import { isRequestParam } from "./param-surfaces";
import type { RequestParam } from "./param-surfaces";
import {
    pinModelRequest,
    requestModelKey,
    SESSION_REQUEST_CODEC,
    sessionRequestKey,
} from "./session-request";

interface SessionRequestControls {
    params: RequestParam[];
    webSearchMode: WebSearchMode;
    builtinWebSearch: boolean;
    setParam: (name: string, state: ParamState) => void;
    setWebSearchMode: (mode: WebSearchMode) => void;
    /**
     * What the next turn runs on, pinning its choices for the session; absent
     * while no model is selected.
     */
    turnTarget: (() => TurnTarget) | undefined;
}

/**
 * The stored request choices of one session for the selected model `choice`,
 * and the target of each turn the session sends.
 */
export function useSessionRequest(
    sessionKey: string,
    providers: readonly Provider[],
    choice: ModelChoice | null,
): SessionRequestControls {
    const [stored, setStored] = useStoredValue(
        sessionRequestKey(sessionKey),
        SESSION_REQUEST_CODEC,
    );
    const setWebSearchMode = (webSearchMode: WebSearchMode) =>
        setStored({ ...stored, webSearchMode });

    const endpoint = providers
        .flatMap(({ endpoints }) => endpoints)
        .find(({ id }) => id === choice?.endpointId);
    const model = endpoint?.models.find(({ id }) => id === choice?.model);
    if (choice === null || endpoint === undefined || model === undefined) {
        return {
            params: [],
            webSearchMode: stored.webSearchMode === "tool" ? "tool" : "off",
            builtinWebSearch: false,
            setParam: () => {},
            setWebSearchMode,
            turnTarget: undefined,
        };
    }

    const { apiFormat } = endpoint;
    const { capabilities, params: specs } = model;
    const modelKey = requestModelKey(choice);
    const states = stored.params[modelKey] ?? {};
    const params = paramControls(apiFormat, specs, states).filter(
        isRequestParam,
    );
    const webSearchMode = webSearchModeFor(
        stored.webSearchMode,
        apiFormat,
        capabilities,
        specs,
    );
    return {
        params,
        webSearchMode,
        builtinWebSearch: offersBuiltinWebSearch(
            apiFormat,
            capabilities,
            specs,
        ),
        setParam: (name, state) =>
            setStored({
                ...stored,
                params: {
                    ...stored.params,
                    [modelKey]: { ...states, [name]: state },
                },
            }),
        setWebSearchMode,
        turnTarget: () => {
            setStored(pinModelRequest(stored, modelKey, params, webSearchMode));
            return {
                choice,
                webSearchMode,
                params: turnParams(params, webSearchMode),
            };
        },
    };
}
