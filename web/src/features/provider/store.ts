import { create } from "zustand";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { Provider } from "@/gen/wire/Provider";
import { providerClient } from "@/rpc/clients";
import { LOADING_STATE, READY_STATE, singleFlight } from "@/store/loaded-hook";
import type { LoadState } from "@/store/loaded-hook";

export type { CapabilityCatalogItem, Model, ParamCatalogItem, Provider };

export interface ProviderPatch {
    name?: string;
    baseUrl?: string;
    apiKey?: string;
    enabled?: boolean;
    apiPath?: string;
    modelsPath?: string;
    models?: Model[];
}

export interface NewProvider {
    apiFormat: ApiFormat;
    identifier: string;
    name: string;
    baseUrl: string;
    apiKey: string;
    apiPath: string;
    modelsPath: string;
}

export interface ProviderState {
    list: Provider[];
    capabilityCatalog: CapabilityCatalogItem[];
    paramCatalog: ParamCatalogItem[];
    loadState: LoadState;
    refresh: () => Promise<void>;
    create: (input: NewProvider) => Promise<Provider>;
    update: (id: string, patch: ProviderPatch) => Promise<void>;
    reset: (id: string) => Promise<void>;
    remove: (id: string) => Promise<void>;
    fetchModels: (id: string) => Promise<string[]>;
    newModels: (
        apiFormat: ApiFormat,
        baseUrl: string,
        ids: string[],
    ) => Promise<Model[]>;
    checkProvider: (id: string, model: string) => Promise<void>;
}

export const useProviderStore = create<ProviderState>()((set, get) => ({
    list: [],
    capabilityCatalog: [],
    paramCatalog: [],
    loadState: LOADING_STATE,

    refresh: singleFlight(async () => {
        if (get().loadState.status === "error") {
            set({ loadState: LOADING_STATE });
        }
        try {
            const res = await providerClient.listProviders();
            set({
                list: res.providers,
                capabilityCatalog: res.capabilityCatalog,
                paramCatalog: res.paramCatalog,
                loadState: READY_STATE,
            });
        } catch (error) {
            set({ loadState: { status: "error", error } });
        }
    }),

    create: async (input) => {
        const created = await providerClient.createProvider({
            ...input,
            models: [],
        });
        set((s) => ({ list: [...s.list, created] }));
        return created;
    },

    update: async (id, patch) => {
        replaceProvider(
            set,
            await providerClient.updateProvider({ id, ...patch }),
        );
    },

    reset: async (id) => {
        replaceProvider(set, await providerClient.resetProvider({ id }));
    },

    remove: async (id) => {
        await providerClient.deleteProvider({ id });
        set((s) => ({ list: s.list.filter((p) => p.id !== id) }));
    },

    fetchModels: (id) => providerClient.fetchModels({ id }),

    newModels: (apiFormat, baseUrl, ids) =>
        providerClient.newModels({ apiFormat, baseUrl, ids }),

    checkProvider: (id, model) => providerClient.checkProvider({ id, model }),
}));

function replaceProvider(
    set: (updater: (state: ProviderState) => Partial<ProviderState>) => void,
    updated: Provider,
): void {
    set((s) => ({
        list: s.list.map((p) => (p.id === updated.id ? updated : p)),
    }));
}
