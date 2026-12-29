import { createStore } from "zustand";
import type { StoreApi } from "zustand";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { Provider } from "@/gen/wire/Provider";
import type { ProviderEndpoint } from "@/gen/wire/ProviderEndpoint";

import { connectionOf, connectionPatch } from "./connection";
import type { ConnectionValues } from "./connection";
import type { EndpointPatch } from "./store";

/** What the user typed for the open provider and the engine has not stored. */
export interface ProviderDrafts {
    name: string | null;
    connection: Partial<ConnectionValues>;
    /** The connection fields the engine refused. */
    failure: ClientFailure | undefined;
    /** The model fields the engine refused. */
    modelsFailure: ClientFailure | undefined;
}

export const NO_DRAFTS: ProviderDrafts = {
    name: null,
    connection: {},
    failure: undefined,
    modelsFailure: undefined,
};

export const createProviderDrafts = (): StoreApi<ProviderDrafts> =>
    createStore(() => NO_DRAFTS);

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
