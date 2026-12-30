import { createStore } from "zustand";
import type { StoreApi } from "zustand";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { Provider } from "@/gen/wire/Provider";
import type { ProviderEndpoint } from "@/gen/wire/ProviderEndpoint";
import { toFailure } from "@/rpc/errors";
import { fieldFailure } from "@/store/save-queue";

import { connectionOf, connectionPatch } from "./connection";
import type { ConnectionValues } from "./connection";
import type { EndpointPatch } from "./store";

/** What the user typed for one endpoint and the engine has not stored. */
export interface EndpointDrafts {
    connection: Partial<ConnectionValues>;
    /** The connection fields the engine refused. */
    failure: ClientFailure | undefined;
    /** Why the last save of the models failed. */
    modelsFailure: ClientFailure | undefined;
}

/** The unsaved edits of a provider page, each under the ID of its owner. */
export interface ProviderDrafts {
    /** The typed names by provider ID. */
    names: Partial<Record<string, string>>;
    /** The drafts of the endpoints by endpoint ID. */
    endpoints: Partial<Record<string, EndpointDrafts>>;
}

const NO_ENDPOINT_DRAFTS: EndpointDrafts = {
    connection: {},
    failure: undefined,
    modelsFailure: undefined,
};

export const createProviderDrafts = (): StoreApi<ProviderDrafts> =>
    createStore(() => ({ names: {}, endpoints: {} }));

export const providerNameDraft = (
    { names }: ProviderDrafts,
    providerId: string,
): string | null => names[providerId] ?? null;

export const endpointDrafts = (
    { endpoints }: ProviderDrafts,
    endpointId: string,
): EndpointDrafts => endpoints[endpointId] ?? NO_ENDPOINT_DRAFTS;

export const setNameDraft = (
    drafts: StoreApi<ProviderDrafts>,
    providerId: string,
    name: string,
): void =>
    drafts.setState(({ names }) => ({
        names: { ...names, [providerId]: name },
    }));

/** Drops the name draft of `providerId` unless it changed since `sent`. */
export const clearNameDraft = (
    drafts: StoreApi<ProviderDrafts>,
    providerId: string,
    sent: string | null,
): void =>
    drafts.setState(({ names }) =>
        names[providerId] === sent
            ? { names: without(names, (id) => id === providerId) }
            : {},
    );

/** Merges what `change` returns into the drafts of `endpointId`. */
export const changeEndpointDrafts = (
    drafts: StoreApi<ProviderDrafts>,
    endpointId: string,
    change: (current: EndpointDrafts) => Partial<EndpointDrafts>,
): void =>
    drafts.setState((state) => {
        const current = endpointDrafts(state, endpointId);
        return {
            endpoints: {
                ...state.endpoints,
                [endpointId]: { ...current, ...change(current) },
            },
        };
    });

export const clearEndpointDrafts = (
    drafts: StoreApi<ProviderDrafts>,
    endpointId: string,
): void =>
    drafts.setState(({ endpoints }) => ({
        endpoints: without(endpoints, (id) => id === endpointId),
    }));

/** Drops the drafts of `providerId` and of all its endpoints. */
export const clearProviderDrafts = (
    drafts: StoreApi<ProviderDrafts>,
    providerId: string,
): void =>
    drafts.setState(({ names, endpoints }) => ({
        names: without(names, (id) => id === providerId),
        endpoints: without(endpoints, (id) => id.startsWith(`${providerId}:`)),
    }));

/**
 * The name to store for the typed `name`, if it differs from the stored one; a
 * blank one, which the engine replaces by the default name, always differs.
 */
export function newName(
    { name: storedName }: Provider,
    name: string | null,
): string | undefined {
    const next = name?.trim();
    return next === storedName ? undefined : next;
}

export function newConnection(
    endpoint: ProviderEndpoint,
    typed: Partial<ConnectionValues>,
): EndpointPatch {
    const saved = connectionOf(endpoint);
    return connectionPatch({ ...saved, ...typed }, saved);
}

export const hasFields = (value: object): boolean =>
    Object.keys(value).length > 0;

/** Whether anything typed for `provider` or its endpoints is not stored. */
export const hasUnstoredInput = (
    state: ProviderDrafts,
    provider: Provider,
): boolean =>
    newName(provider, providerNameDraft(state, provider.id)) !== undefined ||
    provider.endpoints.some((endpoint) => {
        const { connection } = endpointDrafts(state, endpoint.id);
        return hasFields(newConnection(endpoint, connection));
    });

/**
 * Runs `save` and records in `slot` of `endpointId` why it failed, unless the
 * drafts of that endpoint were discarded meanwhile.
 */
export async function markRefusal(
    drafts: StoreApi<ProviderDrafts>,
    endpointId: string,
    slot: "failure" | "modelsFailure",
    save: () => Promise<void>,
): Promise<void> {
    changeEndpointDrafts(drafts, endpointId, () => ({ [slot]: undefined }));
    try {
        await save();
    } catch (cause) {
        if (drafts.getState().endpoints[endpointId] !== undefined) {
            changeEndpointDrafts(drafts, endpointId, () => ({
                [slot]:
                    slot === "failure" ? fieldFailure(cause) : toFailure(cause),
            }));
        }
        throw cause;
    }
}

const without = <T>(
    owned: Partial<Record<string, T>>,
    dropped: (id: string) => boolean,
): Partial<Record<string, T>> =>
    Object.fromEntries(Object.entries(owned).filter(([id]) => !dropped(id)));
