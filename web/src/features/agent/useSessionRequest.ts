import { useEffect } from "react";

import type { ModelChoice } from "@/gen/surface/ModelChoice";
import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { ParamState } from "@/gen/wire/ParamState";
import type { Provider } from "@/gen/wire/Provider";
import type { SessionSettings } from "@/gen/wire/SessionSettings";
import type { WebSearchMode } from "@/gen/wire/WebSearchMode";
import {
    offersBuiltinWebSearch,
    paramControls,
    turnParams,
    webSearchModeFor,
} from "@/surface/surface";

import { isRequestParam } from "./param-surfaces";
import type { RequestParam } from "./param-surfaces";
import {
    EMPTY_SESSION_SETTINGS,
    pinModelRequest,
    requestModelKey,
    withModelParamState,
    withWebSearchMode,
} from "./session-request";
import { useActiveSessionStore } from "./store";

export interface PreparedTurn {
    target: TurnTarget;
    settings: SessionSettings;
    submittedSettings: SessionSettings;
}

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
    /**
     * Snapshots the home stage choices and computes the first turn target with
     * pinned settings without mutating the home draft settings in place.
     */
    prepareTurn: (() => PreparedTurn) | undefined;
}

/**
 * The engine-stored request choices of one session for the selected model
 * `choice`, and the target of each turn the session sends.
 */
export function useSessionRequest(
    sessionKey: string,
    providers: readonly Provider[],
    choice: ModelChoice | null,
): SessionRequestControls {
    const stored = useActiveSessionStore(
        (state) => state.sessionSettings[sessionKey] ?? EMPTY_SESSION_SETTINGS,
    );
    const loadSessionSettings = useActiveSessionStore(
        (state) => state.loadSessionSettings,
    );
    const setSessionSettings = useActiveSessionStore(
        (state) => state.setSessionSettings,
    );

    useEffect(() => {
        void loadSessionSettings(sessionKey);
    }, [sessionKey, loadSessionSettings]);

    const setWebSearchMode = (webSearchMode: WebSearchMode) =>
        setSessionSettings(
            sessionKey,
            withWebSearchMode(stored, webSearchMode),
        );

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
            prepareTurn: undefined,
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
    const buildTurn = (): PreparedTurn => ({
        target: {
            choice,
            webSearchMode,
            params: turnParams(params, webSearchMode),
        },
        settings: pinModelRequest(stored, modelKey, params, webSearchMode),
        submittedSettings: stored,
    });
    return {
        params,
        webSearchMode,
        builtinWebSearch: offersBuiltinWebSearch(
            apiFormat,
            capabilities,
            specs,
        ),
        setParam: (name, state) =>
            setSessionSettings(
                sessionKey,
                withModelParamState(stored, modelKey, name, state),
            ),
        setWebSearchMode,
        turnTarget: () => {
            const prepared = buildTurn();
            setSessionSettings(sessionKey, prepared.settings);
            return prepared.target;
        },
        prepareTurn: buildTurn,
    };
}
