import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { rpcFailure } from "@/testing/engine";

import {
    createSaveQueue,
    MIN_SAVING_MS,
    SAVED_HOLD_MS,
    SHOW_DELAY_MS,
} from "./save-queue";

const offline = new RpcError(ENGINE_DISCONNECTED);
const refused = rpcFailure({
    invalid_fields: [{ field: "provider_base_url", rule: "malformed" }],
});

const after = (ms: number, cause?: Error) => () =>
    new Promise<void>((resolve, reject) => {
        setTimeout(() => {
            if (cause === undefined) {
                resolve();
            } else {
                reject(cause);
            }
        }, ms);
    });

const failing = (cause: Error) => () => Promise.reject(cause);

/** A queue with every state it showed, in order. */
const observed = () => {
    const queue = createSaveQueue();
    const states: string[] = [];
    const unsubscribe = queue.subscribe(() => {
        states.push(queue.getStatus().state);
    });
    return { queue, states, unsubscribe };
};

const causes = (queue: ReturnType<typeof createSaveQueue>) => {
    const status = queue.getStatus();
    return status.state === "failed" ? [...status.causes] : [];
};

beforeEach(() => {
    vi.useFakeTimers();
});

afterEach(() => {
    vi.useRealTimers();
});

it("goes straight to saved for a fast save and hides it after the hold", async () => {
    const { queue, states } = observed();

    queue.commit("a", after(SHOW_DELAY_MS - 1));
    await vi.advanceTimersByTimeAsync(SHOW_DELAY_MS);
    expect(states).toEqual(["saved"]);
    await vi.advanceTimersByTimeAsync(SAVED_HOLD_MS - 2);
    expect(states).toEqual(["saved"]);
    await vi.advanceTimersByTimeAsync(2);
    expect(states).toEqual(["saved", "idle"]);
});

it("shows saving for its minimum time once a save is slow", async () => {
    const { queue, states } = observed();

    queue.commit("a", after(SHOW_DELAY_MS + 10));
    await vi.advanceTimersByTimeAsync(SHOW_DELAY_MS);
    expect(states).toEqual(["saving"]);
    await vi.advanceTimersByTimeAsync(MIN_SAVING_MS - 1);
    expect(states).toEqual(["saving"]);
    await vi.advanceTimersByTimeAsync(1);
    expect(states).toEqual(["saving", "saved"]);
});

it("leaves saving at once when the save outlasts the minimum", async () => {
    const { queue, states } = observed();

    queue.commit("a", after(SHOW_DELAY_MS + MIN_SAVING_MS + 100, offline));
    await vi.advanceTimersByTimeAsync(SHOW_DELAY_MS + MIN_SAVING_MS + 99);
    expect(states).toEqual(["saving"]);
    await vi.advanceTimersByTimeAsync(1);
    expect(states).toEqual(["saving", "failed"]);
});

it("stays in saving when another save starts during the minimum time", async () => {
    const { queue, states } = observed();

    queue.commit("a", after(SHOW_DELAY_MS + 10));
    await vi.advanceTimersByTimeAsync(SHOW_DELAY_MS + 100);
    queue.commit("b", after(MIN_SAVING_MS));
    await vi.advanceTimersByTimeAsync(MIN_SAVING_MS - 1);
    expect(states).toEqual(["saving"]);
    await vi.advanceTimersByTimeAsync(1);
    expect(states).toEqual(["saving", "saved"]);
});

it("restarts the hold in place for every fast save while saved shows", async () => {
    const { queue, states } = observed();

    queue.commit("a", after(0));
    await vi.advanceTimersByTimeAsync(SAVED_HOLD_MS - 50);
    queue.commit("b", after(100));
    await vi.advanceTimersByTimeAsync(100 + SAVED_HOLD_MS - 1);
    expect(states).toEqual(["saved"]);
    await vi.advanceTimersByTimeAsync(1);
    expect(states).toEqual(["saved", "idle"]);
});

it("runs one save at a time and replaces a waiting save of the same key", async () => {
    const { queue } = observed();
    const log: string[] = [];
    const logged = (name: string) => async () => {
        log.push(`${name} starts`);
        await after(10)();
        log.push(`${name} ends`);
    };

    queue.commit("a", logged("a1"));
    queue.commit("a", logged("a2"));
    queue.commit("b", logged("b"));
    queue.commit("a", logged("a3"));
    const flushed = queue.flush();
    await vi.advanceTimersByTimeAsync(30);

    expect(await flushed).toBe(true);
    expect(log).toEqual([
        "a1 starts",
        "a1 ends",
        "a3 starts",
        "a3 ends",
        "b starts",
        "b ends",
    ]);
});

it("keeps the failures of other keys when a key is saved again", async () => {
    const { queue } = observed();

    queue.commit("a", failing(offline));
    queue.commit("b", failing(refused));
    expect(await queue.flush()).toBe(false);
    expect(causes(queue)).toEqual([
        ["a", offline],
        ["b", refused],
    ]);

    queue.commit("a", after(0));
    const flushed = queue.flush();
    await vi.advanceTimersByTimeAsync(0);
    expect(await flushed).toBe(false);
    expect(causes(queue)).toEqual([["b", refused]]);
    expect(queue.hasFailed("a")).toBe(false);
    expect(queue.hasFailed("b")).toBe(true);
});

it("forgets a failure whose key already waits to be saved again", async () => {
    const { queue, states } = observed();

    queue.commit("a", after(10, offline));
    queue.commit("a", after(10));
    await vi.advanceTimersByTimeAsync(20);

    expect(states).toEqual(["saved"]);
});

it("retries only the saves that no refused field holds back", async () => {
    const { queue } = observed();
    const flaky = vi
        .fn<() => Promise<void>>()
        .mockRejectedValueOnce(offline)
        .mockResolvedValue();
    const invalid = vi.fn<() => Promise<void>>().mockRejectedValue(refused);
    queue.commit("a", flaky);
    queue.commit("b", invalid);
    await queue.flush();

    queue.retry();
    expect(await queue.flush()).toBe(false);

    expect(flaky).toHaveBeenCalledTimes(2);
    expect(invalid).toHaveBeenCalledOnce();
    expect(causes(queue)).toEqual([["b", refused]]);
});

it("returns to idle once every failure is discarded", async () => {
    const { queue, states } = observed();
    queue.commit("a", failing(offline));
    queue.commit("b", failing(refused));
    await queue.flush();

    queue.discard("a");
    expect(causes(queue)).toEqual([["b", refused]]);
    queue.discard("b");

    expect(states).toEqual(["failed", "failed", "idle"]);
    expect(queue.hasUnsaved()).toBe(false);
});

it("drops waiting saves and the failure of the one that runs", async () => {
    const { queue, states } = observed();
    const waiting = vi.fn<() => Promise<void>>().mockResolvedValue();
    queue.commit("a", after(10, offline));
    queue.commit("b", waiting);
    expect(queue.hasUnsaved()).toBe(true);

    queue.discard();
    const flushed = queue.flush();
    await vi.advanceTimersByTimeAsync(10);

    expect(await flushed).toBe(true);
    expect(waiting).not.toHaveBeenCalled();
    expect(states).toEqual([]);
});

it("keeps the running save of another key when one key is discarded", async () => {
    const { queue } = observed();
    queue.commit("a", after(10, offline));
    queue.discard("b");
    await vi.advanceTimersByTimeAsync(10);

    expect(causes(queue)).toEqual([["a", offline]]);
});

it("finishes a save without timers once nobody observes the queue", async () => {
    const { queue, states, unsubscribe } = observed();
    queue.commit("a", after(10));
    unsubscribe();
    expect(vi.getTimerCount()).toBe(1);
    await vi.advanceTimersByTimeAsync(10);

    expect(vi.getTimerCount()).toBe(0);
    expect(states).toEqual([]);
    expect(await queue.flush()).toBe(true);
});

it("tells the draft that failed from one edited since", async () => {
    const { queue } = observed();
    const draft = { url: "nope" };
    queue.commit("a", failing(offline), draft);
    await queue.flush();

    expect(queue.isRefused("a", draft)).toBe(true);
    expect(queue.isRefused("a", { url: "nope" })).toBe(false);
    expect(queue.isRefused("b", draft)).toBe(false);
});
