import { createStore } from "zustand";
import type { StoreApi } from "zustand";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import { fieldFailure } from "@/store/save-queue";
import type { SaveQueue } from "@/store/save-queue";
import type { UnsavedEdits } from "@/ui";

import { changedFields, connectionOf, connectionPatch } from "./connection";
import type { ConnectionValues } from "./connection";
import type { ModelsChange } from "./models-change";
import { useProviderStore } from "./store";
import type { EndpointPatch, Provider, ProviderEndpoint } from "./store";

/** What the user typed for the open provider and the engine has not stored. */
export interface ProviderDrafts {
    name: string | null;
    connection: Partial<ConnectionValues>;
    /** The connection fields the engine refused. */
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

/**
 * Saves the edits of one provider and its open endpoint through the queue of
 * its page.
 */
export interface ProviderEdits extends UnsavedEdits {
    /** Saves the typed name unless the engine refused this very one. */
    commitName: () => void;
    /** Saves the typed connection unless the engine refused this very one. */
    commitConnection: () => void;
    /** Saves the typed edits; resolves whether the engine stored them. */
    storeDrafts: () => Promise<boolean>;
    setEnabled: (enabled: boolean) => Promise<void>;
    /**
     * Saves the typed edits before another endpoint opens; resolves whether the
     * engine stored them.
     */
    leaveEndpoint: () => Promise<boolean>;
    /**
     * Saves the change named `key` to the stored models; resolves whether it
     * was stored.
     */
    changeModels: (key: string, change: ModelsChange) => Promise<boolean>;
    reset: () => void;
    remove: () => void;
}

/**
 * The edits of provider `id` with its endpoint `endpointId` open. Every save
 * reads the drafts and the stored settings once it runs, so it starts from what
 * the saves before it left.
 */
export function providerEdits(
    id: string,
    endpointId: string,
    queue: SaveQueue,
    drafts: StoreApi<ProviderDrafts>,
): ProviderEdits {
    const { rename, updateEndpoint, reset, remove } =
        useProviderStore.getState();
    const stored = () =>
        useProviderStore.getState().list.find((item) => item.id === id);
    const storedEndpoint = () =>
        stored()?.endpoints.find((item) => item.id === endpointId);

    const hasDrafts = () => {
        const provider = stored();
        const endpoint = storedEndpoint();
        const { name, connection } = drafts.getState();
        return (
            provider !== undefined &&
            endpoint !== undefined &&
            (newName(provider, name) !== undefined ||
                hasFields(newConnection(endpoint, connection)))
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
            await rename(id, name);
        }
        drafts.setState(({ name: typed }) => ({
            name: typed === sent ? null : typed,
        }));
    };

    const saveConnection = async () => {
        const endpoint = storedEndpoint();
        const { connection: sent } = drafts.getState();
        if (endpoint === undefined) {
            return;
        }
        const patch = newConnection(endpoint, sent);
        if (hasFields(patch)) {
            await marking("failure", () => updateEndpoint(endpointId, patch));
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
        const endpoint = storedEndpoint();
        const { connection } = drafts.getState();
        if (endpoint !== undefined && hasFields(connection)) {
            commitDraft(
                "connection",
                connection,
                hasFields(newConnection(endpoint, connection)),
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
                queue.commit(`enabled:${endpointId}`, () =>
                    updateEndpoint(endpointId, { enabled }),
                );
            }
        },
        leaveEndpoint: async () => {
            const left = await storeDrafts();
            if (left) {
                drafts.setState({
                    failure: undefined,
                    modelsFailure: undefined,
                });
            }
            return left;
        },
        changeModels: async (key, change) => {
            if (!(await storeDrafts())) {
                return false;
            }
            let changed = false;
            queue.commit(`models:${endpointId}:${key}`, async () => {
                await marking("modelsFailure", async () => {
                    const endpoint = storedEndpoint();
                    if (endpoint === undefined) {
                        return;
                    }
                    const models = change(endpoint.models);
                    if (models !== endpoint.models) {
                        await updateEndpoint(endpointId, { models });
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

/**
 * The name to store for the typed `name`, if it differs from the stored one; a
 * blank one, which the engine replaces by the default name, always differs.
 */
function newName(
    { name: storedName }: Provider,
    name: string | null,
): string | undefined {
    const next = name?.trim();
    return next === storedName ? undefined : next;
}

function newConnection(
    endpoint: ProviderEndpoint,
    typed: Partial<ConnectionValues>,
): EndpointPatch {
    const saved = connectionOf(endpoint);
    return connectionPatch({ ...saved, ...typed }, saved);
}

const hasFields = (value: object): boolean => Object.keys(value).length > 0;
