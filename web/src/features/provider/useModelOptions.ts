import type { ModelFeatures } from "./store";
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
    models: { id: string; name: string; features: ModelFeatures }[];
}

/**
 * The enabled models of every enabled provider, and every provider with only
 * its enabled models.
 */
export function useModelOptions(): {
    options: ModelOption[];
    providers: ModelProviderGroup[];
} {
    const providers: ModelProviderGroup[] = useProviders((s) => s.list).map(
        (provider) => ({
            id: provider.id,
            name: provider.name,
            enabled: provider.enabled,
            models: provider.models
                .filter((model) => model.enabled)
                .map(({ id, name, features }) => ({ id, name, features })),
        }),
    );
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
    };
}
