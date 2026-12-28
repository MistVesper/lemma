import { createStore } from "zustand";
import type { StoreApi } from "zustand";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { ApiFormat } from "@/gen/wire/ApiFormat";
import { fieldFailure } from "@/store/save-queue";
import type { SaveQueue } from "@/store/save-queue";
import type { UnsavedEdits } from "@/ui";

import { changedFields, connectionOf, connectionPatch } from "./connection";
import type { ConnectionValues } from "./connection";
import type { ModelsChange } from "./models-change";
import { useProviderStore } from "./store";
import type { Provider, ProviderPatch } from "./store";

/** What the user typed for the open provider and the engine has not stored. */
export interface ProviderDrafts {
    name: string | null;
    connection: Partial<ConnectionValues>;
    /** The connection or API format fields the engine refused. */
    failure: ClientFailure | undefined;
    /** The model fields the engine refused. */
    modelsFailure: ClientFailure | undefined;
}

const NO_DRAFTS: ProviderDrafts = {
    name: null,
    connection: {},
    failure: undefined,
    modelsFailure: undefined,
};

export const createProviderDrafts = (): StoreApi<ProviderDrafts> =>
    createStore(() => NO_DRAFTS);

/** Saves the edits of one provider through the queue of its page. */
export interface ProviderEdits extends UnsavedEdits {
    /** Saves the typed name unless the engine refused this very one. */
    commitName: () => void;
    /** Saves the typed connection unless the engine refused this very one. */
    commitConnection: () => void;
    /** Saves the typed edits; resolves whether the engine stored them. */
    storeDrafts: () => Promise<boolean>;
    setEnabled: (enabled: boolean) => Promise<void>;
    switchFormat: (apiFormat: ApiFormat) => Promise<void>;
    /**
     * Saves the change named `key` to the stored models; resolves whether it
     * was stored.
     */
    changeModels: (key: string, change: ModelsChange) => Promise<boolean>;
    reset: () => void;
    remove: () => void;
}

/**
 * The edits of provider `id`. Every save reads the drafts and the stored
 * provider once it runs, so it starts from what the saves before it left.
 */
export function providerEdits(
    id: string,
    queue: SaveQueue,
    drafts: StoreApi<ProviderDrafts>,
): ProviderEdits {
    const { update, reset, remove } = useProviderStore.getState();
    const stored = () =>
        useProviderStore.getState().list.find((item) => item.id === id);

    const hasDrafts = () => {
        const provider = stored();
        const { name, connection } = drafts.getState();
        return (
            provider !== undefined &&
            (newName(provider, name) !== undefined ||
                hasFields(newConnection(provider, connection)))
        );
    };

    /** Runs `save`, keeping the fields it names as refused in `slot`. */
    const marking = async (
        slot: "failure" | "modelsFailure",
        save: () => Promise<void>,
    ) => {
        drafts.setState({ [slot]: undefined });
        try {
            await save();
        } catch (cause) {
            drafts.setState({ [slot]: fieldFailure(cause) });
            throw cause;
        }
    };

    const saveName = async () => {
        const provider = stored();
        const { name: sent } = drafts.getState();
        if (provider === undefined) {
            return;
        }
        const name = newName(provider, sent);
        if (name !== undefined) {
            await update(id, { name });
        }
        drafts.setState(({ name: typed }) => ({
            name: typed === sent ? null : typed,
        }));
    };

    const saveConnection = async () => {
        const provider = stored();
        const { connection: sent } = drafts.getState();
        if (provider === undefined) {
            return;
        }
        const patch = newConnection(provider, sent);
        if (hasFields(patch)) {
            await marking("failure", () => update(id, patch));
        }
        drafts.setState(({ connection }) => ({
            connection: changedFields(connection, sent),
        }));
    };

    /** Queues `save` for `draft`, or drops the refused edit the user took back. */
    const commitDraft = (
        key: string,
        draft: unknown,
        changed: boolean,
        save: () => Promise<void>,
        clear: Partial<ProviderDrafts>,
    ) => {
        if (changed || queue.isBusy()) {
            queue.commit(key, save, draft);
        } else {
            queue.discard(key);
            drafts.setState(clear);
        }
    };

    const queueName = () => {
        const provider = stored();
        const { name } = drafts.getState();
        if (provider !== undefined && name !== null) {
            const changed = newName(provider, name) !== undefined;
            commitDraft("name", name, changed, saveName, { name: null });
        }
    };

    const queueConnection = () => {
        const provider = stored();
        const { connection } = drafts.getState();
        if (provider !== undefined && hasFields(connection)) {
            commitDraft(
                "connection",
                connection,
                hasFields(newConnection(provider, connection)),
                saveConnection,
                { connection: {}, failure: undefined },
            );
        }
    };

    const storeDrafts = async () => {
        if (!hasDrafts()) {
            return true;
        }
        queueName();
        queueConnection();
        await queue.flush();
        return !queue.hasFailed("name") && !queue.hasFailed("connection");
    };

    const discard = () => {
        queue.discard();
        drafts.setState(NO_DRAFTS);
    };

    return {
        exist: () => hasDrafts() || queue.hasUnsaved(),
        save: () => {
            queueName();
            queueConnection();
            return queue.flush();
        },
        discard,
        commitName: () => {
            if (!queue.isRefused("name", drafts.getState().name)) {
                queueName();
            }
        },
        commitConnection: () => {
            const { connection } = drafts.getState();
            if (!queue.isRefused("connection", connection)) {
                queueConnection();
            }
        },
        storeDrafts,
        setEnabled: async (enabled) => {
            if (await storeDrafts()) {
                queue.commit("enabled", () => update(id, { enabled }));
            }
        },
        switchFormat: async (apiFormat) => {
            if (await storeDrafts()) {
                queue.commit("format", () =>
                    marking("failure", () => update(id, { apiFormat })),
                );
            }
        },
        changeModels: async (key, change) => {
            if (!(await storeDrafts())) {
                return false;
            }
            let changed = false;
            queue.commit(`models:${key}`, async () => {
                await marking("modelsFailure", async () => {
                    const provider = stored();
                    if (provider === undefined) {
                        return;
                    }
                    const { apiFormat } = provider;
                    const models = change(provider.models);
                    if (models !== provider.models) {
                        await update(id, { apiFormat, models });
                    }
                });
                changed = true;
            });
            await queue.flush();
            return changed;
        },
        reset: () => {
            discard();
            queue.commit("reset", () => reset(id));
        },
        remove: () => {
            discard();
            queue.commit("remove", () => remove(id));
        },
    };
}

/** The name to store for the typed `name`, if it differs from the stored one. */
function newName(
    { identifier, name: storedName }: Provider,
    name: string | null,
): string | undefined {
    if (name === null) {
        return undefined;
    }
    const next = name.trim() === "" ? identifier : name.trim();
    return next === storedName ? undefined : next;
}

function newConnection(
    provider: Provider,
    typed: Partial<ConnectionValues>,
): ProviderPatch {
    const saved = connectionOf(provider);
    return connectionPatch({ ...saved, ...typed }, saved);
}

const hasFields = (value: object): boolean => Object.keys(value).length > 0;
