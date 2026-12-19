import { create } from "zustand";

import { ProviderSource } from "@/gen/lemma/v1/provider_pb";
import type {
    ApiFormat,
    CapabilityCatalogItem,
    Model,
    Provider,
    ParamCatalogItem,
} from "@/gen/lemma/v1/provider_pb";
import { providerClient } from "@/rpc/clients";
import { LOADING_STATE, READY_STATE, singleFlight } from "@/store/loaded-hook";
import type { LoadState } from "@/store/loaded-hook";

export { ProviderSource };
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
    checkProvider: (id: string, model: string) => Promise<string>;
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
            const res = await providerClient.listProviders({});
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
        const res = await providerClient.createProvider(input);
        if (res.provider === undefined) {
            throw new Error("no provider in response");
        }
        const created = res.provider;
        set((s) => ({ list: [...s.list, created] }));
        return created;
    },

    update: async (id, patch) => {
        const res = await providerClient.updateProvider({
            id,
            name: patch.name,
            baseUrl: patch.baseUrl,
            apiKey: patch.apiKey,
            enabled: patch.enabled,
            apiPath: patch.apiPath,
            modelsPath: patch.modelsPath,
            models:
                patch.models === undefined
                    ? undefined
                    : { models: patch.models },
        });
        replaceProvider(set, id, res.provider);
    },

    reset: async (id) => {
        const res = await providerClient.resetProvider({ id });
        replaceProvider(set, id, res.provider);
    },

    remove: async (id) => {
        await providerClient.deleteProvider({ id });
        set((s) => ({ list: s.list.filter((p) => p.id !== id) }));
    },

    fetchModels: async (id) => {
        const res = await providerClient.fetchModels({ id });
        return res.models;
    },

    newModels: async (apiFormat, baseUrl, ids) => {
        const res = await providerClient.newModels({ apiFormat, baseUrl, ids });
        return res.models;
    },

    checkProvider: async (id, model) => {
        const res = await providerClient.checkProvider({ id, model });
        return res.error;
    },
}));

function replaceProvider(
    set: (updater: (state: ProviderState) => Partial<ProviderState>) => void,
    id: string,
    updated: Provider | undefined,
): void {
    if (updated === undefined) {
        return;
    }
    set((s) => ({ list: s.list.map((p) => (p.id === id ? updated : p)) }));
}
