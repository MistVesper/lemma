import { createStore } from "zustand";
import type { StoreApi } from "zustand";

import { fieldFailure } from "@/store/save-queue";
import type { SaveQueue } from "@/store/save-queue";
import type { UnsavedEdits } from "@/ui/hooks/useUnsavedGuard";

import {
    draftOf,
    filledRows,
    isChanged,
    settingsOf,
    withStored,
} from "./environment-draft";
import type { EnvironmentDraft, RefusedDraft } from "./environment-draft";
import { useEnvironmentStore } from "./store";

const SAVE_KEY = "environment";

/** The content of the form and what the engine refused of it. */
export interface EnvironmentFormState {
    draft: EnvironmentDraft;
    refused: RefusedDraft | undefined;
}

const storedState = (): EnvironmentFormState => ({
    draft: draftOf(useEnvironmentStore.getState().environment),
    refused: undefined,
});

export const createEnvironmentForm = (): StoreApi<EnvironmentFormState> =>
    createStore(storedState);

/** Saves the form through the queue of its page. */
export interface EnvironmentEdits extends UnsavedEdits {
    /** Changes the form without saving it. */
    edit: (patch: Partial<EnvironmentDraft>) => void;
    /**
     * Saves the whole form when it differs from what is stored, unless the
     * engine refused this very form.
     */
    commit: () => void;
}

/** Each save sends the whole form as it is once the save runs. */
export function environmentEdits(
    queue: SaveQueue,
    form: StoreApi<EnvironmentFormState>,
): EnvironmentEdits {
    const isEdited = () =>
        isChanged(
            filledRows(form.getState().draft),
            useEnvironmentStore.getState().environment,
        );

    const save = async () => {
        const sent = filledRows(form.getState().draft);
        const { environment, update } = useEnvironmentStore.getState();
        if (!isChanged(sent, environment)) {
            form.setState({ refused: undefined });
            return;
        }
        try {
            const stored = await update(settingsOf(sent));
            form.setState(({ draft }) => ({
                draft: withStored(draft, sent, stored),
                refused: undefined,
            }));
        } catch (cause) {
            const failure = fieldFailure(cause);
            form.setState({
                refused: failure === undefined ? undefined : { failure, sent },
            });
            throw cause;
        }
    };

    const queueForm = () => {
        if (isEdited() || queue.isBusy()) {
            queue.commit(SAVE_KEY, save, form.getState().draft);
        } else {
            queue.discard(SAVE_KEY);
            form.setState({ refused: undefined });
        }
    };

    return {
        exist: () => isEdited() || queue.hasUnsaved(),
        save: () => {
            queueForm();
            return queue.flush();
        },
        discard: () => {
            queue.discard();
            form.setState(storedState());
        },
        edit: (patch) =>
            form.setState(({ draft }) => ({ draft: { ...draft, ...patch } })),
        commit: () => {
            if (!queue.isRefused(SAVE_KEY, form.getState().draft)) {
                queueForm();
            }
        },
    };
}
