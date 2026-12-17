import { create } from "zustand";

import {
    SetWebProviderOrderRequest_Function as WebFunctionProto,
    WebProvider_Kind,
} from "@/gen/lemma/v1/provider_pb";
import type { WebProvider } from "@/gen/lemma/v1/provider_pb";
import { providerClient } from "@/rpc/clients";
import { LOADING_STATE, READY_STATE, singleFlight } from "@/store/loaded-hook";
import type { LoadState } from "@/store/loaded-hook";

export type { WebProvider };
export { WebProvider_Kind as WebProviderKind };

export type WebFunction = "search" | "fetch";

export interface WebProviderPatch {
    apiKey?: string;
    enabled?: boolean;
}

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
            const res = await providerClient.listWebProviders({});
            set({ list: res.providers, loadState: READY_STATE });
        } catch (error) {
            set({ loadState: { status: "error", error } });
        }
    }),

    update: async (id, patch) => {
        const res = await providerClient.updateWebProvider({ id, ...patch });
        const updated = res.provider;
        if (updated === undefined) {
            return;
        }
        set((state) => ({
            list: state.list.map((item) => (item.id === id ? updated : item)),
        }));
    },

    setOrder: async (fn, ids) => {
        const res = await providerClient.setWebProviderOrder({
            function:
                fn === "search"
                    ? WebFunctionProto.SEARCH
                    : WebFunctionProto.FETCH,
            ids,
        });
        set({ list: res.providers });
    },
}));

/**
 * Returns whether a web backend is active (enabled and configured with a key if
 * hosted).
 */
export function isWebProviderActive(provider: WebProvider): boolean {
    return (
        provider.enabled &&
        (provider.kind === WebProvider_Kind.NATIVE || provider.apiKey !== "")
    );
}
