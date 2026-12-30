import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { createStore } from "zustand";

import {
    createLoadedHook,
    loadFailed,
    LOADING,
    ready,
    readyValue,
    singleFlight,
} from "./loaded-hook";
import type { Loadable } from "./loaded-hook";

describe("singleFlight", () => {
    it("deduplicates concurrent calls and allows subsequent calls after settling", async () => {
        const first = Promise.withResolvers<undefined>();
        const second = Promise.withResolvers<undefined>();
        const task = vi
            .fn<() => Promise<void>>()
            .mockReturnValueOnce(first.promise)
            .mockReturnValueOnce(second.promise);
        const run = singleFlight(task);

        const a = run();
        const b = run();
        expect(a).toBe(b);
        expect(task).toHaveBeenCalledTimes(1);

        first.resolve(undefined);
        await Promise.all([a, b]);

        const c = run();
        expect(task).toHaveBeenCalledTimes(2);
        second.resolve(undefined);
        await c;
    });

    it("clears the in-flight slot on failure so callers can retry", async () => {
        const failed = Promise.withResolvers<undefined>();
        const task = vi
            .fn<() => Promise<void>>()
            .mockReturnValueOnce(failed.promise)
            .mockResolvedValueOnce();
        const run = singleFlight(task);

        const a = run();
        const b = run();
        failed.reject(new Error("boom"));

        await expect(a).rejects.toThrow("boom");
        await expect(b).rejects.toThrow("boom");

        await expect(run()).resolves.toBeUndefined();
        expect(task).toHaveBeenCalledTimes(2);
    });
});

function makeRetryableStore(fetchList: () => Promise<string[]>) {
    return createStore<{
        data: Loadable<string[]>;
        refresh: () => Promise<void>;
    }>()((set, get) => ({
        data: LOADING,
        refresh: singleFlight(async () => {
            if (get().data.status === "error") {
                set({ data: LOADING });
            }
            try {
                set({ data: ready(await fetchList()) });
            } catch (error) {
                set({ data: loadFailed(error) });
            }
        }),
    }));
}

describe("createLoadedHook", () => {
    it("transitions loading -> error -> ready on manual retry without infinite loops", async () => {
        const failed = Promise.withResolvers<string[]>();
        const succeeded = Promise.withResolvers<string[]>();
        const failure = new Error("offline");
        const fetchList = vi
            .fn<() => Promise<string[]>>()
            .mockReturnValueOnce(failed.promise)
            .mockReturnValueOnce(succeeded.promise);
        const store = makeRetryableStore(fetchList);
        const useTestItems = createLoadedHook(store);

        const first = renderHook(() =>
            useTestItems((state) => readyValue(state.data)),
        );
        const second = renderHook(() => useTestItems());

        expect(fetchList).toHaveBeenCalledTimes(1);
        expect(first.result.current).toBeUndefined();
        failed.reject(failure);

        await waitFor(() => {
            expect(second.result.current.data).toEqual({
                status: "error",
                error: failure,
            });
        });
        expect(fetchList).toHaveBeenCalledTimes(1);

        act(() => {
            void second.result.current.refresh();
        });
        expect(fetchList).toHaveBeenCalledTimes(2);
        succeeded.resolve(["a"]);

        await waitFor(() => {
            expect(first.result.current).toEqual(["a"]);
            expect(second.result.current.data.status).toBe("ready");
        });

        const third = renderHook(() =>
            useTestItems((state) => readyValue(state.data)),
        );
        expect(third.result.current).toEqual(["a"]);
        expect(fetchList).toHaveBeenCalledTimes(2);
    });
});
