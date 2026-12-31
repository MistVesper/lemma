import { useMemo } from "react";

import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { Provider } from "@/gen/wire/Provider";
import { pickModel } from "@/surface/surface";

/** A model the user chose while `over` was the latest reply model. */
export interface PickedModel {
    choice: ModelChoice;
    over: ModelChoice | undefined;
}

/**
 * Resolves the active model for an open session: a session-local pick while
 * `lastModel` has not changed, else `lastModel`, else the engine
 * `defaultModel`, else the first offered model.
 */
export function resolveOpenSessionModel(
    providers: readonly Provider[],
    lastModel: ModelChoice | undefined,
    picked: PickedModel | null,
    defaultModel: ModelChoice | undefined,
): ModelChoice | null {
    const lastUsed =
        picked !== null && isSameModel(picked.over, lastModel)
            ? picked.choice
            : lastModel;
    return pickModel(providers, lastUsed, defaultModel);
}

/**
 * The model the next turn of an open session runs on. Picking a model updates
 * only the open session's in-memory choice without changing the engine
 * default.
 */
export function useModelSelection(
    providers: readonly Provider[],
    lastModel: ModelChoice | undefined,
    defaultModel: ModelChoice | undefined,
    picked: PickedModel | null,
    onPick: (picked: PickedModel) => void,
): { model: ModelChoice | null; selectModel: (choice: ModelChoice) => void } {
    const model = useMemo(
        () =>
            resolveOpenSessionModel(providers, lastModel, picked, defaultModel),
        [providers, lastModel, picked, defaultModel],
    );

    const selectModel = (choice: ModelChoice) => {
        onPick({ choice, over: lastModel });
    };

    return { model, selectModel };
}

export function isSameModel(
    a: ModelChoice | null | undefined,
    b: ModelChoice | null | undefined,
): boolean {
    return a?.endpointId === b?.endpointId && a?.model === b?.model;
}
