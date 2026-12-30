import { useEffect } from "react";
import { useStore } from "zustand";
import type { StoreApi } from "zustand";
import { useShallow } from "zustand/react/shallow";

/** Data loaded over RPC, whose value exists only once it is `ready`. */
export type Loadable<T> =
    | { status: "loading" }
    | { status: "error"; error: unknown }
    | { status: "ready"; value: T };

export const LOADING: Loadable<never> = { status: "loading" };

export function ready<T>(value: T): Loadable<T> {
    return { status: "ready", value };
}

export function loadFailed(error: unknown): Loadable<never> {
    return { status: "error", error };
}

/** `data` with its value changed by `change` once it is ready. */
export function mapReady<T, U>(
    data: Loadable<T>,
    change: (value: T) => U,
): Loadable<U> {
    return data.status === "ready" ? ready(change(data.value)) : data;
}

/** The value of `data`, or undefined while it is not ready. */
export function readyValue<T>(data: Loadable<T>): T | undefined {
    return data.status === "ready" ? data.value : undefined;
}

interface LoadedHook<S> {
    (): S;
    <T>(selector: (state: S) => T): T;
}

/**
 * Builds a feature data hook that triggers `refresh()` while `data` is
 * `"loading"` and subscribes with shallow equality.
 */
export function createLoadedHook<
    S extends { data: Loadable<unknown>; refresh: () => Promise<void> },
>(store: StoreApi<S>): LoadedHook<S> {
    function useLoaded(): S;
    function useLoaded<T>(selector: (state: S) => T): T;

    function useLoaded<T>(selector?: (state: S) => T): S | T {
        const status = useStore(store, (state) => state.data.status);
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
