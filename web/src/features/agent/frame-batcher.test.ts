import { afterEach, expect, it, vi } from "vitest";

import { createFrameBatcher } from "./frame-batcher";

afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
});

const countingBatcher = () => {
    let flushes = 0;
    const batcher = createFrameBatcher(() => {
        flushes += 1;
    });
    return { batcher, flushes: () => flushes };
};

it("coalesces deltas into one flush on the next frame, flushes now on demand, and drops cancelled deltas", async () => {
    vi.useFakeTimers();
    const { batcher, flushes } = countingBatcher();

    batcher.flushNow();
    batcher.scheduleDelta();
    batcher.scheduleDelta();
    expect(flushes()).toBe(0);
    await vi.advanceTimersByTimeAsync(20);
    expect(flushes()).toBe(1);
    await vi.advanceTimersByTimeAsync(300);
    expect(flushes()).toBe(1);

    batcher.scheduleDelta();
    batcher.flushNow();
    expect(flushes()).toBe(2);
    batcher.scheduleDelta();
    batcher.cancel();
    await vi.advanceTimersByTimeAsync(300);
    expect(flushes()).toBe(2);
});

it("flushes on the 250 ms timer while a hidden tab runs no frames", async () => {
    vi.useFakeTimers();
    const cancelFrame = vi.fn<(id: number) => void>();
    vi.stubGlobal("requestAnimationFrame", () => 7);
    vi.stubGlobal("cancelAnimationFrame", cancelFrame);
    const { batcher, flushes } = countingBatcher();

    batcher.scheduleDelta();
    await vi.advanceTimersByTimeAsync(249);
    expect(flushes()).toBe(0);
    await vi.advanceTimersByTimeAsync(1);

    expect(flushes()).toBe(1);
    expect(cancelFrame).toHaveBeenCalledWith(7);
});
