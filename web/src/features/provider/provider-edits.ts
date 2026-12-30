import type { StoreApi } from "zustand";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import { readyValue } from "@/store/loaded-hook";
import type { SaveQueue } from "@/store/save-queue";
import type { UnsavedEdits } from "@/ui/hooks/useUnsavedGuard";

import { changedFields } from "./connection";
import type { ModelsChange } from "./models-change";
import {
    changeEndpointDrafts,
    clearEndpointDrafts,
    clearNameDraft,
    clearProviderDrafts,
    endpointDrafts,
    hasFields,
    hasUnstoredInput,
    markRefusal,
    newConnection,
    newName,
    providerNameDraft,
} from "./provider-drafts";
import type { ProviderDrafts } from "./provider-drafts";
import {
    discardSaves,
    isEndpointKey,
    isProviderKey,
    saveKeys,
} from "./provider-save-keys";
import { useProviderStore } from "./store";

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
     * Saves the typed edits, then adds an endpoint of `apiFormat` at the base
     * URL of the open one; resolves whether it can open.
     */
    addEndpoint: (apiFormat: ApiFormat) => Promise<boolean>;
    /** Removes the open endpoint and gives up its unsaved edits. */
    removeEndpoint: () => void;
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
    const {
        rename,
        updateEndpoint,
        addEndpoint,
        removeEndpoint,
        reset,
        remove,
    } = useProviderStore.getState();
    const stored = () =>
        readyValue(useProviderStore.getState().data)?.list.find(
            (item) => item.id === id,
        );
    const storedEndpoint = (owner = endpointId) =>
        stored()?.endpoints.find((item) => item.id === owner);

    const hasDrafts = () => {
        const provider = stored();
        return (
            provider !== undefined &&
            hasUnstoredInput(drafts.getState(), provider)
        );
    };

    const hasFailures = () =>
        [...queue.unsavedKeys()].some(
            (key) => isProviderKey(key, id) && queue.hasFailed(key),
        );

    const saveName = async () => {
        const provider = stored();
        const sent = providerNameDraft(drafts.getState(), id);
        if (provider === undefined) {
            return;
        }
        const name = newName(provider, sent);
        if (name !== undefined) {
            await rename(id, name);
        }
        clearNameDraft(drafts, id, sent);
    };

    const saveConnection = async (owner: string) => {
        const endpoint = storedEndpoint(owner);
        const { connection: sent } = endpointDrafts(drafts.getState(), owner);
        if (endpoint === undefined) {
            return;
        }
        const patch = newConnection(endpoint, sent);
        if (hasFields(patch)) {
            await markRefusal(drafts, owner, "failure", () =>
                updateEndpoint(owner, patch),
            );
        }
        changeEndpointDrafts(drafts, owner, ({ connection }) => ({
            connection: changedFields(connection, sent),
        }));
    };

    const queueName = () => {
        const provider = stored();
        const name = providerNameDraft(drafts.getState(), id);
        if (provider === undefined || name === null) {
            return;
        }
        if (newName(provider, name) !== undefined || queue.isBusy()) {
            queue.commit(saveKeys.name(id), saveName, name);
        } else {
            queue.discard(saveKeys.name(id));
            clearNameDraft(drafts, id, name);
        }
    };

    const queueConnection = (owner: string) => {
        const endpoint = storedEndpoint(owner);
        const { connection } = endpointDrafts(drafts.getState(), owner);
        if (endpoint === undefined || !hasFields(connection)) {
            return;
        }
        const key = saveKeys.connection(owner);
        if (hasFields(newConnection(endpoint, connection)) || queue.isBusy()) {
            queue.commit(key, () => saveConnection(owner), connection);
        } else {
            queue.discard(key);
            changeEndpointDrafts(drafts, owner, () => ({
                connection: {},
                failure: undefined,
            }));
        }
    };

    const queueDrafts = () => {
        queueName();
        for (const endpoint of stored()?.endpoints ?? []) {
            queueConnection(endpoint.id);
        }
    };

    const storeDrafts = async () => {
        if (!hasDrafts()) {
            return true;
        }
        queueDrafts();
        await queue.flush();
        return (
            !queue.hasFailed(saveKeys.name(id)) &&
            !queue.hasFailed(saveKeys.connection(endpointId))
        );
    };

    const discard = () => {
        discardSaves(queue, (key) => isProviderKey(key, id));
        clearProviderDrafts(drafts, id);
    };

    const discardEndpoint = () => {
        discardSaves(queue, (key) => isEndpointKey(key, endpointId));
        clearEndpointDrafts(drafts, endpointId);
    };

    const leaveEndpoint = async () => {
        const left = await storeDrafts();
        if (left) {
            changeEndpointDrafts(drafts, endpointId, () => ({
                failure: undefined,
                modelsFailure: undefined,
            }));
        }
        return left;
    };

    return {
        exist: () => hasDrafts() || queue.isBusy() || hasFailures(),
        save: async () => {
            queueDrafts();
            await queue.flush();
            return !hasFailures();
        },
        discard,
        commitName: () => {
            const name = providerNameDraft(drafts.getState(), id);
            if (!queue.isRefused(saveKeys.name(id), name)) {
                queueName();
            }
        },
        commitConnection: () => {
            const { connection } = endpointDrafts(
                drafts.getState(),
                endpointId,
            );
            const key = saveKeys.connection(endpointId);
            if (!queue.isRefused(key, connection)) {
                queueConnection(endpointId);
            }
        },
        storeDrafts,
        setEnabled: async (enabled) => {
            if (await storeDrafts()) {
                queue.commit(saveKeys.enabled(endpointId), () =>
                    updateEndpoint(endpointId, { enabled }),
                );
            }
        },
        leaveEndpoint,
        addEndpoint: async (apiFormat) => {
            const left = await leaveEndpoint();
            const source = storedEndpoint();
            if (!left || source === undefined) {
                return false;
            }
            queue.commit(saveKeys.addEndpoint(id, apiFormat), async () => {
                await addEndpoint(id, apiFormat, source.baseUrl);
            });
            await queue.flush();
            const added = stored()?.endpoints.some(
                (endpoint) => endpoint.apiFormat === apiFormat,
            );
            return added === true && leaveEndpoint();
        },
        removeEndpoint: () => {
            discardEndpoint();
            queue.commit(saveKeys.removeEndpoint(endpointId), async () => {
                await removeEndpoint(endpointId);
                discardEndpoint();
            });
        },
        changeModels: async (key, change) => {
            if (!(await storeDrafts())) {
                return false;
            }
            let changed = false;
            queue.commit(saveKeys.models(endpointId, key), async () => {
                await markRefusal(
                    drafts,
                    endpointId,
                    "modelsFailure",
                    async () => {
                        const endpoint = storedEndpoint();
                        if (endpoint === undefined) {
                            return;
                        }
                        const models = change(endpoint.models);
                        if (models !== endpoint.models) {
                            await updateEndpoint(endpointId, { models });
                        }
                    },
                );
                changed = true;
            });
            await queue.flush();
            return changed;
        },
        reset: () => {
            discard();
            queue.commit(saveKeys.reset(id), () => reset(id));
        },
        remove: () => {
            discard();
            queue.commit(saveKeys.removeProvider(id), async () => {
                await remove(id);
                discard();
            });
        },
    };
}
