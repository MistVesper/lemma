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

export interface Model {
    id: string;
    toolCalling: boolean;
}

interface ProviderBase {
    id: string;
    apiKey: string;
    enabled: boolean;
    apiFormat: ApiFormat;
    identifier: string;
    name: string;
    models: Model[];
}

export interface CustomProvider extends ProviderBase {
    source: "custom";
    baseUrl: string;
    apiPath: string;
    modelsPath: string;
}

export interface PredefinedProvider extends ProviderBase {
    source: "predefined";
}

/** A configured provider as the settings pages and the model picker read it. */
export type Provider = CustomProvider | PredefinedProvider;

export interface CustomProviderPatch {
    name?: string;
    baseUrl?: string;
    apiKey?: string;
    enabled?: boolean;
    models?: Model[];
    apiPath?: string;
    modelsPath?: string;
}

export interface PredefinedProviderPatch {
    apiKey?: string;
    enabled?: boolean;
}

interface NewCustomProvider {
    apiFormat: ApiFormat;
    identifier: string;
    name: string;
    baseUrl: string;
    apiKey: string;
    models: Model[];
    apiPath?: string;
    modelsPath?: string;
}

export interface ProviderState {
    list: Provider[];
    loaded: boolean;
    refresh: () => Promise<void>;
    create: (input: NewCustomProvider) => Promise<Provider>;
    updateCustom: (id: string, patch: CustomProviderPatch) => Promise<void>;
    updatePredefined: (
        id: string,
        patch: PredefinedProviderPatch,
    ) => Promise<void>;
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

export const useProviderStore = create<ProviderState>()((set, get) => ({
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
            models: input.models.map((m) => toProtoModel(m, input.apiFormat)),
        });
        if (res.provider === undefined) {
            throw new Error("no provider in response");
        }
        const provider = toProvider(res.provider);
        set((s) => ({ list: [...s.list, provider] }));
        return provider;
    },

    updateCustom: async (id, patch) => {
        const apiFormat =
            get().list.find((p) => p.id === id)?.apiFormat ?? "openai";
        const res = await providerClient.updateProvider({
            id,
            name: patch.name,
            baseUrl: patch.baseUrl,
            apiKey: patch.apiKey,
            enabled: patch.enabled,
            models:
                patch.models === undefined
                    ? undefined
                    : {
                          models: patch.models.map((m) =>
                              toProtoModel(m, apiFormat),
                          ),
                      },
            apiPath: patch.apiPath,
            modelsPath: patch.modelsPath,
        });
        replaceProvider(set, id, res.provider);
    },

    updatePredefined: async (id, patch) => {
        const res = await providerClient.updateProvider({
            id,
            apiKey: patch.apiKey,
            enabled: patch.enabled,
        });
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
    const base = {
        id: p.id,
        apiKey: p.apiKey,
        enabled: p.enabled,
        apiFormat: toApiFormat(p.apiFormat),
        identifier: p.identifier,
        name: p.name,
        models: p.models.map(toStoreModel),
    };
    if (p.source === ProviderSourceProto.PREDEFINED) {
        return { ...base, source: "predefined" };
    }
    if (p.source === ProviderSourceProto.CUSTOM) {
        return {
            ...base,
            source: "custom",
            baseUrl: p.baseUrl,
            apiPath: p.apiPath,
            modelsPath: p.modelsPath,
        };
    }
    throw new Error("no source in provider response");
}

function toStoreModel(m: ModelProto): Model {
    const toolCalling =
        m.features.case === undefined ? false : m.features.value.tools;
    return { id: m.id, toolCalling };
}

function toProtoModel(
    m: Model,
    apiFormat: ApiFormat,
): MessageInitShape<typeof ModelSchema> {
    switch (apiFormat) {
        case "openai_responses":
            return {
                id: m.id,
                name: m.id,
                enabled: true,
                features: {
                    case: "openaiResponses",
                    value: {
                        tools: m.toolCalling,
                        stream: { defaultValue: true },
                        store: { defaultValue: false },
                    },
                },
            };
        case "anthropic":
            return {
                id: m.id,
                name: m.id,
                enabled: true,
                features: {
                    case: "anthropic",
                    value: {
                        tools: m.toolCalling,
                        stream: { defaultValue: true },
                        maxTokens: { max: 32768, defaultValue: 32768 },
                    },
                },
            };
        case "gemini":
            return {
                id: m.id,
                name: m.id,
                enabled: true,
                features: {
                    case: "gemini",
                    value: {
                        tools: m.toolCalling,
                        stream: { defaultValue: true },
                        store: { defaultValue: false },
                    },
                },
            };
        case "openai":
            return {
                id: m.id,
                name: m.id,
                enabled: true,
                features: {
                    case: "openaiChat",
                    value: {
                        tools: m.toolCalling,
                        streamIncludeUsage: true,
                        stream: { defaultValue: true },
                    },
                },
            };
    }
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
