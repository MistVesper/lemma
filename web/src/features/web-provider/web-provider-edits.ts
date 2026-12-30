import { createStore } from "zustand";
import type { StoreApi } from "zustand";

import type { WebFunction } from "@/gen/wire/WebFunction";
import type { WebProvider } from "@/gen/wire/WebProvider";
import { readyValue } from "@/store/loaded-hook";
import type { SaveQueue } from "@/store/save-queue";
import type { UnsavedEdits } from "@/ui/hooks/useUnsavedGuard";

import { useWebProviderStore } from "./store";

/** What the user changed and the engine has not stored. */
interface WebProviderDrafts {
    /** API keys as typed, by backend. */
    keys: Readonly<Record<string, string>>;
    /** Backend ids in the chosen order, by function. */
    orders: Readonly<Partial<Record<WebFunction, readonly string[]>>>;
}

const NO_DRAFTS: WebProviderDrafts = { keys: {}, orders: {} };

export const createWebProviderDrafts = (): StoreApi<WebProviderDrafts> =>
    createStore(() => NO_DRAFTS);

/** Saves the edits of the web backends through the queue of their page. */
interface WebProviderEdits extends UnsavedEdits {
    typeKey: (id: string, key: string) => void;
    /** Saves the typed key unless the engine refused this very one. */
    commitKey: (id: string) => void;
    setEnabled: (id: string, enabled: boolean) => Promise<void>;
    reorder: (fn: WebFunction, ids: string[]) => void;
}

/** Every save reads the drafts and the stored backends once it runs. */
export function webProviderEdits(
    queue: SaveQueue,
    drafts: StoreApi<WebProviderDrafts>,
): WebProviderEdits {
    const { update, setOrder } = useWebProviderStore.getState();
    const isTyped = (provider: WebProvider) => {
        const key = drafts.getState().keys[provider.id];
        return key !== undefined && key.trim() !== provider.apiKey;
    };
    const dropKey = (id: string, sent: string | undefined) =>
        drafts.setState(({ keys }) => ({
            keys: Object.fromEntries(
                Object.entries(keys).filter(
                    ([owner, key]) => owner !== id || key !== sent,
                ),
            ),
        }));

    const saveKey = async (id: string) => {
        const provider = stored(id);
        const sent = drafts.getState().keys[id];
        if (provider !== undefined && sent !== undefined && isTyped(provider)) {
            await update(id, { apiKey: sent.trim() });
        }
        dropKey(id, sent);
    };

    const queueKey = (id: string) => {
        const provider = stored(id);
        const typed = drafts.getState().keys[id];
        if (provider === undefined || typed === undefined) {
            return;
        }
        if (isTyped(provider) || queue.isBusy()) {
            queue.commit(keyOf(id), () => saveKey(id), typed);
        } else {
            queue.discard(keyOf(id));
            dropKey(id, typed);
        }
    };

    const hasDrafts = () => storedProviders().some(isTyped);

    const saveOrder = async (fn: WebFunction) => {
        const sent = drafts.getState().orders[fn];
        if (sent !== undefined) {
            await setOrder(fn, [...sent]);
            drafts.setState(({ orders }) =>
                orders[fn] === sent
                    ? { orders: { ...orders, [fn]: undefined } }
                    : {},
            );
        }
    };

    return {
        exist: () => hasDrafts() || queue.hasUnsaved(),
        save: () => {
            for (const id of Object.keys(drafts.getState().keys)) {
                queueKey(id);
            }
            return queue.flush();
        },
        discard: () => {
            queue.discard();
            drafts.setState(NO_DRAFTS);
        },
        typeKey: (id, key) =>
            drafts.setState(({ keys }) => ({ keys: { ...keys, [id]: key } })),
        commitKey: (id) => {
            if (!queue.isRefused(keyOf(id), drafts.getState().keys[id])) {
                queueKey(id);
            }
        },
        setEnabled: async (id, enabled) => {
            const provider = stored(id);
            if (provider !== undefined && isTyped(provider)) {
                queueKey(id);
                await queue.flush();
                if (queue.hasFailed(keyOf(id))) {
                    return;
                }
            }
            queue.commit(`enabled:${id}`, () => update(id, { enabled }));
        },
        reorder: (fn, ids) => {
            drafts.setState(({ orders }) => ({
                orders: { ...orders, [fn]: ids },
            }));
            queue.commit(`order:${fn}`, () => saveOrder(fn));
        },
    };
}

const keyOf = (id: string): string => `key:${id}`;

const storedProviders = (): readonly WebProvider[] =>
    readyValue(useWebProviderStore.getState().data) ?? [];

const stored = (id: string): WebProvider | undefined =>
    storedProviders().find((item) => item.id === id);
