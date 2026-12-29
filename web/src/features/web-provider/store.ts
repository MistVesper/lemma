import { create } from "zustand";

import type { UpdateWebProviderRequest } from "@/gen/wire/UpdateWebProviderRequest";
import type { WebFunction } from "@/gen/wire/WebFunction";
import type { WebProvider } from "@/gen/wire/WebProvider";
import { providerClient } from "@/rpc/clients";
import {
    createLoadedHook,
    LOADING_STATE,
    READY_STATE,
    singleFlight,
} from "@/store/loaded-hook";
import type { LoadState } from "@/store/loaded-hook";

export type WebProviderPatch = Omit<UpdateWebProviderRequest, "id">;

export interface WebProviderState {
    list: WebProvider[];
    loadState: LoadState;
    refresh: () => Promise<void>;
    update: (id: string, patch: WebProviderPatch) => Promise<void>;
    setOrder: (fn: WebFunction, ids: string[]) => Promise<void>;
}

export const useWebProviderStore = create<WebProviderState>()((set, get) => ({
    list: [],
    loadState: LOADING_STATE,

    refresh: singleFlight(async () => {
        if (get().loadState.status === "error") {
            set({ loadState: LOADING_STATE });
        }
        try {
            const list = await providerClient.listWebProviders();
            set({ list, loadState: READY_STATE });
        } catch (error) {
            set({ loadState: { status: "error", error } });
        }
    }),

    update: async (id, patch) => {
        const updated = await providerClient.updateWebProvider({
            id,
            ...patch,
        });
        set((state) => ({
            list: state.list.map((item) => (item.id === id ? updated : item)),
        }));
    },

    setOrder: async (fn, ids) => {
        const list = await providerClient.setWebProviderOrder({
            function: fn,
            ids,
        });
        set({ list });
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
