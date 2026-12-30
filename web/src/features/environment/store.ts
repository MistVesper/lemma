import { create } from "zustand";

import type { Environment } from "@/gen/wire/Environment";
import type { UpdateEnvironmentRequest } from "@/gen/wire/UpdateEnvironmentRequest";
import { environmentClient } from "@/rpc/clients";
import {
    createLoadedHook,
    loadFailed,
    LOADING,
    ready,
    singleFlight,
} from "@/store/loaded-hook";
import type { Loadable } from "@/store/loaded-hook";

/** What the user can set of an environment. */
export type EnvironmentSettings = UpdateEnvironmentRequest;

interface EnvironmentState {
    /** What the engine stores. */
    data: Loadable<Environment>;
    refresh: () => Promise<void>;
    /**
     * Replaces all settings of the environment and returns it as the engine
     * stored it.
     */
    update: (next: EnvironmentSettings) => Promise<Environment>;
}

export const useEnvironmentStore = create<EnvironmentState>()((set, get) => ({
    data: LOADING,

    refresh: singleFlight(async () => {
        if (get().data.status === "error") {
            set({ data: LOADING });
        }
        try {
            set({ data: ready(await environmentClient.getEnvironment()) });
        } catch (error) {
            set({ data: loadFailed(error) });
        }
    }),

    update: async (next) => {
        const environment = await environmentClient.updateEnvironment(next);
        set({ data: ready(environment) });
        return environment;
    },
}));

export const useEnvironment = createLoadedHook(useEnvironmentStore);
