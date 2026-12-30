import type { ModelChoice } from "@/gen/surface/ModelChoice";
import type { Provider } from "@/gen/wire/Provider";
import { readyValue } from "@/store/loaded-hook";
import type { Loadable } from "@/store/loaded-hook";

const NO_PROVIDERS: readonly Provider[] = [];

/** The loaded providers; the same empty list until they are ready. */
export function offeredProviders(
    providers: Loadable<readonly Provider[]>,
): readonly Provider[] {
    return readyValue(providers) ?? NO_PROVIDERS;
}

/** The provider whose endpoint served `choice`, unless it was deleted. */
export function providerOf(
    providers: readonly Provider[],
    choice: ModelChoice | undefined,
): Provider | undefined {
    return providers.find(({ endpoints }) =>
        endpoints.some(({ id }) => id === choice?.endpointId),
    );
}

export function contextWindowOf(
    providers: readonly Provider[],
    choice: ModelChoice | null,
): number | undefined {
    return providers
        .flatMap(({ endpoints }) => endpoints)
        .find(({ id }) => id === choice?.endpointId)
        ?.models.find(({ id }) => id === choice?.model)?.contextWindow;
}
