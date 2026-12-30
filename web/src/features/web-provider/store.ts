import { create } from "zustand";

import type { UpdateWebProviderRequest } from "@/gen/wire/UpdateWebProviderRequest";
import type { WebFunction } from "@/gen/wire/WebFunction";
import type { WebProvider } from "@/gen/wire/WebProvider";
import { providerClient } from "@/rpc/clients";
import {
    createLoadedHook,
    loadFailed,
    LOADING,
    mapReady,
    ready,
    singleFlight,
} from "@/store/loaded-hook";
import type { Loadable } from "@/store/loaded-hook";

type WebProviderPatch = Omit<UpdateWebProviderRequest, "id">;

interface WebProviderState {
    data: Loadable<WebProvider[]>;
    refresh: () => Promise<void>;
    update: (id: string, patch: WebProviderPatch) => Promise<void>;
    setOrder: (fn: WebFunction, ids: string[]) => Promise<void>;
}

export const useWebProviderStore = create<WebProviderState>()((set, get) => ({
    data: LOADING,

    refresh: singleFlight(async () => {
        if (get().data.status === "error") {
            set({ data: LOADING });
        }
        try {
            set({ data: ready(await providerClient.listWebProviders()) });
        } catch (error) {
            set({ data: loadFailed(error) });
        }
    }),

    update: async (id, patch) => {
        const updated = await providerClient.updateWebProvider({
            id,
            ...patch,
        });
        set(({ data }) => ({
            data: mapReady(data, (list) =>
                list.map((item) => (item.id === id ? updated : item)),
            ),
        }));
    },

    setOrder: async (fn, ids) => {
        const list = await providerClient.setWebProviderOrder({
            function: fn,
            ids,
        });
        set({ data: ready(list) });
    },
}));

export const useWebProviders = createLoadedHook(useWebProviderStore);

/**
 * Returns whether a web backend is active (enabled and configured with a key if
 * hosted).
 */
export function isWebProviderActive(provider: WebProvider): boolean {
    return (
        provider.enabled &&
        (provider.kind === "native" || provider.apiKey !== "")
    );
}
