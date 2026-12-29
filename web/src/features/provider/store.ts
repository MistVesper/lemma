import { create } from "zustand";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { CreateProviderRequest } from "@/gen/wire/CreateProviderRequest";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { Provider } from "@/gen/wire/Provider";
import type { ProviderEndpoint } from "@/gen/wire/ProviderEndpoint";
import type { UpdateProviderEndpointRequest } from "@/gen/wire/UpdateProviderEndpointRequest";
import { providerClient } from "@/rpc/clients";
import { LOADING_STATE, READY_STATE, singleFlight } from "@/store/loaded-hook";
import type { LoadState } from "@/store/loaded-hook";

export type {
    CapabilityCatalogItem,
    Model,
    ParamCatalogItem,
    Provider,
    ProviderEndpoint,
};

export type EndpointPatch = Omit<UpdateProviderEndpointRequest, "endpointId">;

export type NewProvider = Omit<CreateProviderRequest, "models">;

export interface ProviderState {
    list: Provider[];
    capabilityCatalog: CapabilityCatalogItem[];
    paramCatalog: ParamCatalogItem[];
    loadState: LoadState;
    refresh: () => Promise<void>;
    create: (input: NewProvider) => Promise<Provider>;
    rename: (id: string, name: string) => Promise<void>;
    updateEndpoint: (endpointId: string, patch: EndpointPatch) => Promise<void>;
    addEndpoint: (
        providerId: string,
        apiFormat: ApiFormat,
        baseUrl: string,
    ) => Promise<Provider>;
    removeEndpoint: (endpointId: string) => Promise<Provider>;
    reset: (id: string) => Promise<void>;
    remove: (id: string) => Promise<void>;
    fetchModels: (endpointId: string) => Promise<string[]>;
    newModels: (
        apiFormat: ApiFormat,
        baseUrl: string,
        ids: string[],
    ) => Promise<Model[]>;
    checkEndpoint: (endpointId: string, model: string) => Promise<void>;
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

    rename: async (id, name) => {
        replaceProvider(set, await providerClient.updateProvider({ id, name }));
    },

    updateEndpoint: async (endpointId, patch) => {
        replaceProvider(
            set,
            await providerClient.updateProviderEndpoint({
                endpointId,
                ...patch,
            }),
        );
    },

    addEndpoint: async (providerId, apiFormat, baseUrl) => {
        const updated = await providerClient.addProviderEndpoint({
            providerId,
            apiFormat,
            baseUrl,
        });
        replaceProvider(set, updated);
        return updated;
    },

    removeEndpoint: async (endpointId) => {
        const updated = await providerClient.removeProviderEndpoint({
            endpointId,
        });
        replaceProvider(set, updated);
        return updated;
    },

    reset: async (id) => {
        replaceProvider(set, await providerClient.resetProvider({ id }));
    },

    remove: async (id) => {
        await providerClient.deleteProvider({ id });
        set((s) => ({ list: s.list.filter((p) => p.id !== id) }));
    },

    fetchModels: (endpointId) => providerClient.fetchModels({ endpointId }),

    newModels: (apiFormat, baseUrl, ids) =>
        providerClient.newModels({ apiFormat, baseUrl, ids }),

    checkEndpoint: (endpointId, model) =>
        providerClient.checkProvider({ endpointId, model }),
}));

function replaceProvider(
    set: (updater: (state: ProviderState) => Partial<ProviderState>) => void,
    updated: Provider,
): void {
    set((s) => ({
        list: s.list.map((p) => (p.id === updated.id ? updated : p)),
    }));
}
