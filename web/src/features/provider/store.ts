import { create } from "zustand";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { CreateProviderRequest } from "@/gen/wire/CreateProviderRequest";
import type { Model } from "@/gen/wire/Model";
import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { Provider } from "@/gen/wire/Provider";
import type { UpdateProviderEndpointRequest } from "@/gen/wire/UpdateProviderEndpointRequest";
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

export type EndpointPatch = Omit<UpdateProviderEndpointRequest, "endpointId">;

export type NewProvider = Omit<CreateProviderRequest, "models">;

/** The providers with the catalogs their settings are drawn from. */
interface ProviderCatalog {
    list: Provider[];
    defaultModel: ModelChoice | undefined;
    capabilityCatalog: CapabilityCatalogItem[];
    paramCatalog: ParamCatalogItem[];
}

interface ProviderState {
    data: Loadable<ProviderCatalog>;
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
    setDefaultModel: (model: ModelChoice | null) => Promise<void>;
}

export const useProviderStore = create<ProviderState>()((set, get) => {
    const changeList = (change: (list: Provider[]) => Provider[]) =>
        set(({ data }) => ({
            data: mapReady(data, (catalog) => ({
                ...catalog,
                list: change(catalog.list),
            })),
        }));

    const replaceProvider = (updated: Provider) =>
        changeList((list) =>
            list.map((item) => (item.id === updated.id ? updated : item)),
        );

    return {
        data: LOADING,

        refresh: singleFlight(async () => {
            if (get().data.status === "error") {
                set({ data: LOADING });
            }
            try {
                const {
                    providers,
                    defaultModel,
                    capabilityCatalog,
                    paramCatalog,
                } = await providerClient.listProviders();
                set({
                    data: ready({
                        list: providers,
                        defaultModel,
                        capabilityCatalog,
                        paramCatalog,
                    }),
                });
            } catch (error) {
                set({ data: loadFailed(error) });
            }
        }),

        create: async (input) => {
            const created = await providerClient.createProvider({
                ...input,
                models: [],
            });
            changeList((list) => [...list, created]);
            return created;
        },

        rename: async (id, name) => {
            replaceProvider(await providerClient.updateProvider({ id, name }));
        },

        updateEndpoint: async (endpointId, patch) => {
            replaceProvider(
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
            replaceProvider(updated);
            return updated;
        },

        removeEndpoint: async (endpointId) => {
            const updated = await providerClient.removeProviderEndpoint({
                endpointId,
            });
            replaceProvider(updated);
            return updated;
        },

        reset: async (id) => {
            replaceProvider(await providerClient.resetProvider({ id }));
        },

        remove: async (id) => {
            await providerClient.deleteProvider({ id });
            changeList((list) => list.filter((item) => item.id !== id));
        },

        fetchModels: (endpointId) => providerClient.fetchModels({ endpointId }),

        newModels: (apiFormat, baseUrl, ids) =>
            providerClient.newModels({ apiFormat, baseUrl, ids }),

        checkEndpoint: (endpointId, model) =>
            providerClient.checkProvider({ endpointId, model }),

        setDefaultModel: async (model) => {
            await providerClient.setDefaultModel(
                model === null ? {} : { model },
            );
            set(({ data }) => ({
                data: mapReady(data, (catalog) => ({
                    ...catalog,
                    defaultModel: model ?? undefined,
                })),
            }));
        },
    };
});

export const useProviders = createLoadedHook(useProviderStore);
