import type { MessageInitShape } from "@bufbuild/protobuf";
import { create } from "zustand";

import {
    ApiFormat as ApiFormatProto,
    ProviderSource as ProviderSourceProto,
} from "@/gen/lemma/v1/provider_pb";
import type {
    Model as ModelProto,
    ModelSchema,
    Provider as ProviderProto,
} from "@/gen/lemma/v1/provider_pb";
import { providerClient } from "@/rpc/clients";
import { singleFlight } from "@/store/loaded-hook";

import type { ApiFormat } from "./api-format";

/**
 * Format-scoped model feature declarations, kept exactly as the daemon sent
 * them.
 */
export type ModelFeatures = Exclude<
    ModelProto["features"],
    { case: undefined }
>;

/** A model of a provider; saving a model list writes every field back unchanged. */
export interface Model {
    id: string;
    name: string;
    enabled: boolean;
    contextWindow: number | undefined;
    vendor: string;
    releaseDate: string;
    features: ModelFeatures;
}

/** A configured provider as the settings pages and the model picker read it. */
export interface Provider {
    id: string;
    source: "predefined" | "custom";
    vendor: string;
    identifier: string;
    name: string;
    enabled: boolean;
    apiFormat: ApiFormat;
    baseUrl: string;
    apiPath: string;
    modelsPath: string;
    apiKey: string;
    models: Model[];
    presetModified: boolean;
}

export interface ProviderPatch {
    name?: string;
    baseUrl?: string;
    apiKey?: string;
    enabled?: boolean;
    apiPath?: string;
    modelsPath?: string;
    models?: Model[];
}

interface NewProvider {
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
    loaded: boolean;
    refresh: () => Promise<void>;
    create: (input: NewProvider) => Promise<Provider>;
    update: (id: string, patch: ProviderPatch) => Promise<void>;
    reset: (id: string) => Promise<void>;
    remove: (id: string) => Promise<void>;
    fetchModels: (id: string) => Promise<string[]>;
    checkProvider: (id: string, model: string) => Promise<string>;
}

const API_FORMAT_PROTOS: Record<ApiFormat, ApiFormatProto> = {
    openai: ApiFormatProto.OPENAI,
    openai_responses: ApiFormatProto.OPENAI_RESPONSES,
    anthropic: ApiFormatProto.ANTHROPIC,
    gemini: ApiFormatProto.GEMINI,
};

export const useProviderStore = create<ProviderState>()((set) => ({
    list: [],
    loaded: false,

    refresh: singleFlight(async () => {
        const res = await providerClient.listProviders({});
        set({ list: res.providers.map(toProvider), loaded: true });
    }),

    create: async (input) => {
        const res = await providerClient.createProvider({
            ...input,
            apiFormat: API_FORMAT_PROTOS[input.apiFormat],
        });
        if (res.provider === undefined) {
            throw new Error("no provider in response");
        }
        const provider = toProvider(res.provider);
        set((s) => ({ list: [...s.list, provider] }));
        return provider;
    },

    update: async (id, patch) => {
        const res = await providerClient.updateProvider({
            id,
            name: patch.name,
            baseUrl: patch.baseUrl,
            apiKey: patch.apiKey,
            enabled: patch.enabled,
            models:
                patch.models === undefined
                    ? undefined
                    : { models: patch.models.map(toProtoModel) },
            apiPath: patch.apiPath,
            modelsPath: patch.modelsPath,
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

    checkProvider: async (id, model) => {
        const res = await providerClient.checkProvider({ id, model });
        return res.error;
    },
}));

function replaceProvider(
    set: (updater: (state: ProviderState) => Partial<ProviderState>) => void,
    id: string,
    proto: ProviderProto | undefined,
): void {
    if (proto === undefined) {
        return;
    }
    const provider = toProvider(proto);
    set((s) => ({ list: s.list.map((p) => (p.id === id ? provider : p)) }));
}

function toProvider(p: ProviderProto): Provider {
    return {
        id: p.id,
        source: toSource(p.source),
        vendor: p.vendor,
        identifier: p.identifier,
        name: p.name,
        enabled: p.enabled,
        apiFormat: toApiFormat(p.apiFormat),
        baseUrl: p.baseUrl,
        apiPath: p.apiPath,
        modelsPath: p.modelsPath,
        apiKey: p.apiKey,
        models: p.models.map(toStoreModel),
        presetModified: p.presetModified,
    };
}

function toSource(source: ProviderSourceProto): Provider["source"] {
    switch (source) {
        case ProviderSourceProto.PREDEFINED:
            return "predefined";
        case ProviderSourceProto.CUSTOM:
            return "custom";
        default:
            throw new Error("no source in provider response");
    }
}

function toStoreModel(m: ModelProto): Model {
    if (m.features.case === undefined) {
        throw new Error("no features in model response");
    }
    return {
        id: m.id,
        name: m.name,
        enabled: m.enabled,
        contextWindow: m.contextWindow,
        vendor: m.vendor,
        releaseDate: m.releaseDate,
        features: m.features,
    };
}

function toProtoModel(m: Model): MessageInitShape<typeof ModelSchema> {
    return {
        id: m.id,
        name: m.name,
        enabled: m.enabled,
        contextWindow: m.contextWindow,
        vendor: m.vendor,
        releaseDate: m.releaseDate,
        features: m.features,
    };
}

function toApiFormat(format: ApiFormatProto): ApiFormat {
    switch (format) {
        case ApiFormatProto.OPENAI_RESPONSES:
            return "openai_responses";
        case ApiFormatProto.ANTHROPIC:
            return "anthropic";
        case ApiFormatProto.GEMINI:
            return "gemini";
        default:
            return "openai";
    }
}
