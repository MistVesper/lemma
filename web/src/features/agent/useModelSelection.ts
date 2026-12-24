import { useMemo, useState } from "react";

import type { ModelChoice } from "@/gen/surface/ModelChoice";
import type { Provider } from "@/gen/wire/Provider";
import { useStoredValue } from "@/store/useStoredValue";
import type { StoredCodec } from "@/store/useStoredValue";
import { pickModel } from "@/surface/surface";

/** A model the user chose while `over` was the latest reply model. */
interface PickedModel {
    choice: ModelChoice;
    over: ModelChoice | undefined;
}

const MODEL_CODEC: StoredCodec<ModelChoice | null> = {
    parse: (raw) => {
        if (raw === null) {
            return null;
        }
        try {
            const parsed: unknown = JSON.parse(raw);
            return isModelChoice(parsed) ? parsed : null;
        } catch {
            return null;
        }
    },
    serialize: (choice) => JSON.stringify(choice),
};

/**
 * The model the next turn runs on. `lastModel`, the latest reply model on the
 * active path, comes before the stored choice and the first offered model; a
 * model the user picks comes first until `lastModel` changes.
 */
export function useModelSelection(
    providers: readonly Provider[],
    lastModel: ModelChoice | undefined,
): { model: ModelChoice | null; selectModel: (choice: ModelChoice) => void } {
    const [stored, setStored] = useStoredValue("lemma.model", MODEL_CODEC);
    const [picked, setPicked] = useState<PickedModel | null>(null);
    const lastUsed =
        picked !== null && isSameModel(picked.over, lastModel)
            ? picked.choice
            : lastModel;
    const model = useMemo(
        () => pickModel(providers, lastUsed, stored ?? undefined),
        [providers, lastUsed, stored],
    );

    const selectModel = (choice: ModelChoice) => {
        setPicked({ choice, over: lastModel });
        setStored(choice);
    };

    return { model, selectModel };
}

function isSameModel(
    a: ModelChoice | undefined,
    b: ModelChoice | undefined,
): boolean {
    return a?.providerId === b?.providerId && a?.model === b?.model;
}

function isModelChoice(value: unknown): value is ModelChoice {
    return (
        typeof value === "object" &&
        value !== null &&
        "providerId" in value &&
        typeof value.providerId === "string" &&
        value.providerId !== "" &&
        "model" in value &&
        typeof value.model === "string" &&
        value.model !== ""
    );
}
