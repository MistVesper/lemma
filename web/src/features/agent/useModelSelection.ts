import { useMemo } from "react";

import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { Provider } from "@/gen/wire/Provider";
import { pickModel } from "@/surface/surface";

import { EMPTY_SESSION_SETTINGS, withSessionModel } from "./session-request";
import { useActiveSessionStore } from "./store";

/**
 * The model the next turn of session `sessionKey` runs on: its stored choice,
 * else `fallback`, else the engine `defaultModel`, else the first offered
 * model. Selecting a model stores the choice for that session alone and leaves
 * the engine default unchanged.
 */
export function useModelSelection(
    sessionKey: string,
    providers: readonly Provider[],
    fallback: ModelChoice | undefined,
    defaultModel: ModelChoice | undefined,
): { model: ModelChoice | null; selectModel: (choice: ModelChoice) => void } {
    const stored = useActiveSessionStore(
        (state) => state.sessionSettings[sessionKey] ?? EMPTY_SESSION_SETTINGS,
    );
    const setSessionSettings = useActiveSessionStore(
        (state) => state.setSessionSettings,
    );
    const preferred = stored.model ?? fallback;
    const model = useMemo(
        () => pickModel(providers, preferred, defaultModel),
        [providers, preferred, defaultModel],
    );
    return {
        model,
        selectModel: (choice) =>
            setSessionSettings(sessionKey, withSessionModel(stored, choice)),
    };
}
