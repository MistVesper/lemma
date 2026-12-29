import { create } from "zustand";

import type { Environment } from "@/gen/wire/Environment";
import type { UpdateEnvironmentRequest } from "@/gen/wire/UpdateEnvironmentRequest";
import { environmentClient } from "@/rpc/clients";
import {
    createLoadedHook,
    LOADING_STATE,
    READY_STATE,
    singleFlight,
} from "@/store/loaded-hook";
import type { LoadState } from "@/store/loaded-hook";

/** What the user can set of an environment. */
export type EnvironmentSettings = UpdateEnvironmentRequest;

export interface EnvironmentState {
    /** What the engine stores; empty until it is loaded. */
    environment: Environment;
    loadState: LoadState;
    refresh: () => Promise<void>;
    /**
     * Replaces all settings of the environment and returns it as the engine
     * stored it.
     */
    update: (next: EnvironmentSettings) => Promise<Environment>;
}

export const useEnvironmentStore = create<EnvironmentState>()((set, get) => ({
    environment: {
        resolvedShell: "",
        availableShells: [],
        extraPath: [],
        variables: [],
    },
    loadState: LOADING_STATE,

    refresh: singleFlight(async () => {
        if (get().loadState.status === "error") {
            set({ loadState: LOADING_STATE });
        }
        try {
            const environment = await environmentClient.getEnvironment();
            set({ environment, loadState: READY_STATE });
        } catch (error) {
            set({ loadState: { status: "error", error } });
        }
    }),

    update: async (next) => {
        const environment = await environmentClient.updateEnvironment(next);
        set({ environment });
        return environment;
    },
}));

export const useEnvironment = createLoadedHook(useEnvironmentStore);
