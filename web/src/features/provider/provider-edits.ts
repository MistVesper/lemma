import type { StoreApi } from "zustand";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import { readyValue } from "@/store/loaded-hook";
import { fieldFailure } from "@/store/save-queue";
import type { SaveQueue } from "@/store/save-queue";
import type { UnsavedEdits } from "@/ui/hooks/useUnsavedGuard";

import { changedFields } from "./connection";
import type { ModelsChange } from "./models-change";
import {
    hasFields,
    newConnection,
    newName,
    NO_DRAFTS,
} from "./provider-drafts";
import type { ProviderDrafts } from "./provider-drafts";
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

    const leaveEndpoint = async () => {
        const left = await storeDrafts();
        if (left) {
            drafts.setState({ failure: undefined, modelsFailure: undefined });
        }
        return left;
    };

    /** Drops the refused saves and the drafts of the open endpoint alone. */
    const discardEndpoint = () => {
        const status = queue.getStatus();
        const failed = status.state === "failed" ? status.causes.keys() : [];
        for (const key of ["connection", ...failed]) {
            if (
                key === "connection" ||
                key === `enabled:${endpointId}` ||
                key.startsWith(`models:${endpointId}:`)
            ) {
                queue.discard(key);
            }
        }
        drafts.setState({
            connection: {},
            failure: undefined,
            modelsFailure: undefined,
        });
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
        leaveEndpoint,
        addEndpoint: async (apiFormat) => {
            const left = await leaveEndpoint();
            const source = storedEndpoint();
            if (!left || source === undefined) {
                return false;
            }
            queue.commit(`add:${apiFormat}`, async () => {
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
            queue.commit(`remove:${endpointId}`, async () => {
                await removeEndpoint(endpointId);
                discardEndpoint();
            });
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
