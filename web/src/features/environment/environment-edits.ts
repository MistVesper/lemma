import { createStore } from "zustand";
import type { StoreApi } from "zustand";

import type { Environment } from "@/gen/wire/Environment";
import { readyValue } from "@/store/loaded-hook";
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
interface EnvironmentFormState {
    draft: EnvironmentDraft;
    refused: RefusedDraft | undefined;
}

/** Creates the form that shows the stored `environment`. */
export const createEnvironmentForm = (
    environment: Environment,
): StoreApi<EnvironmentFormState> =>
    createStore<EnvironmentFormState>()(() => ({
        draft: draftOf(environment),
        refused: undefined,
    }));

/** Saves the form through the queue of its page. */
interface EnvironmentEdits extends UnsavedEdits {
    /** Changes the form without saving it. */
    edit: (patch: Partial<EnvironmentDraft>) => void;
    /**
     * Saves the whole form when it differs from what is stored, unless the
     * engine refused this very form.
     */
    commit: () => void;
}

const stored = (): Environment | undefined =>
    readyValue(useEnvironmentStore.getState().data);

/** Whether `draft` differs from the environment the engine stores. */
const isUnstored = (draft: EnvironmentDraft): boolean => {
    const environment = stored();
    return environment !== undefined && isChanged(draft, environment);
};

/** Each save sends the whole form as it is once the save runs. */
export function environmentEdits(
    queue: SaveQueue,
    form: StoreApi<EnvironmentFormState>,
): EnvironmentEdits {
    const isEdited = () => isUnstored(filledRows(form.getState().draft));

    const save = async () => {
        const sent = filledRows(form.getState().draft);
        if (!isUnstored(sent)) {
            form.setState({ refused: undefined });
            return;
        }
        try {
            const saved = await useEnvironmentStore
                .getState()
                .update(settingsOf(sent));
            form.setState(({ draft }) => ({
                draft: withStored(draft, sent, saved),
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
            const environment = stored();
            if (environment !== undefined) {
                form.setState({
                    draft: draftOf(environment),
                    refused: undefined,
                });
            }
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
