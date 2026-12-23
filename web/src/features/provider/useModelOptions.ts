import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";

import { useProviders } from "./useProviders";

interface ModelOption {
    providerId: string;
    model: string;
}

/** A provider and its enabled models as sessions pick them. */
export interface ModelProviderGroup {
    id: string;
    name: string;
    enabled: boolean;
    apiFormat: ApiFormat;
    models: Model[];
}

/**
 * The enabled models of every enabled provider, every provider with only its
 * enabled models, and the request parameter catalog.
 */
export function useModelOptions(): {
    options: ModelOption[];
    providers: ModelProviderGroup[];
    paramCatalog: ParamCatalogItem[];
} {
    const { list, paramCatalog } = useProviders((s) => ({
        list: s.list,
        paramCatalog: s.paramCatalog,
    }));
    const providers: ModelProviderGroup[] = list.map((provider) => ({
        id: provider.id,
        name: provider.name,
        enabled: provider.enabled,
        apiFormat: provider.apiFormat,
        models: provider.models.filter((model) => model.enabled),
    }));
    return {
        options: providers
            .filter((p) => p.enabled)
            .flatMap((p) =>
                p.models.map((model) => ({
                    providerId: p.id,
                    model: model.id,
                })),
            ),
        providers,
        paramCatalog,
    };
}
