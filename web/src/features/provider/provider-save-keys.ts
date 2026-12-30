import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { SaveQueue } from "@/store/save-queue";

/**
 * The `SaveQueue` keys of the provider page. The part after the first colon
 * starts with the provider ID, which contains no colon, and an endpoint ID is
 * `<provider ID>:<API format>`.
 */
export const saveKeys = {
    name: (providerId: string) => `name:${providerId}`,
    reset: (providerId: string) => `reset:${providerId}`,
    removeProvider: (providerId: string) => `remove:${providerId}`,
    addEndpoint: (providerId: string, apiFormat: ApiFormat) =>
        `add:${providerId}:${apiFormat}`,
    removeEndpoint: (endpointId: string) => `remove:${endpointId}`,
    connection: (endpointId: string) => `connection:${endpointId}`,
    enabled: (endpointId: string) => `enabled:${endpointId}`,
    models: (endpointId: string, change: string) =>
        `models:${endpointId}:${change}`,
};

/** Whether `key` saves an edit of `providerId` or of one of its endpoints. */
export const isProviderKey = (key: string, providerId: string): boolean =>
    key.split(":", 2)[1] === providerId;

/** Whether `key` saves a setting of `endpointId`. */
export const isEndpointKey = (key: string, endpointId: string): boolean =>
    key === saveKeys.connection(endpointId) ||
    key === saveKeys.enabled(endpointId) ||
    key.startsWith(saveKeys.models(endpointId, ""));

/** Drops the running, waiting, and failed saves whose key is `owned`. */
export function discardSaves(
    queue: SaveQueue,
    owned: (key: string) => boolean,
): void {
    for (const key of queue.unsavedKeys()) {
        if (owned(key)) {
            queue.discard(key);
        }
    }
}
