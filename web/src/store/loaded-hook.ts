import { useEffect } from "react";
import { useStore } from "zustand";
import type { StoreApi } from "zustand";
import { useShallow } from "zustand/react/shallow";

/** Discriminated loading lifecycle state for RPC-backed feature stores. */
export type LoadState =
    | { status: "loading" }
    | { status: "error"; error: unknown }
    | { status: "ready" };

export const LOADING_STATE: LoadState = { status: "loading" };
export const READY_STATE: LoadState = { status: "ready" };

export interface LoadedHook<S> {
    (): S;
    <T>(selector: (state: S) => T): T;
}

/**
 * Builds a feature data hook that triggers `refresh()` while `loadState` is
 * `"loading"` and subscribes with shallow equality.
 */
export function createLoadedHook<
    S extends { loadState: LoadState; refresh: () => Promise<void> },
>(store: StoreApi<S>): LoadedHook<S> {
    function useLoaded(): S;
    function useLoaded<T>(selector: (state: S) => T): T;

    function useLoaded<T>(selector?: (state: S) => T): S | T {
        const status = useStore(store, (state) => state.loadState.status);
        const refresh = useStore(store, (state) => state.refresh);
        useEffect(() => {
            if (status === "loading") {
                void refresh();
            }
        }, [status, refresh]);
        return useStore(
            store,
            useShallow((state: S): S | T =>
                selector === undefined ? state : selector(state),
            ),
        );
    }

    return useLoaded;
}

/**
 * Deduplicates concurrent invocations of `task`, sharing the in-flight promise
 * until it settles.
 */
export function singleFlight(task: () => Promise<void>): () => Promise<void> {
    let pending: Promise<void> | null = null;
    return () => {
        if (pending !== null) {
            return pending;
        }
        pending = task().finally(() => {
            pending = null;
        });
        return pending;
    };
}
