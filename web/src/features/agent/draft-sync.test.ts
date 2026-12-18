import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { createDraftSync, DRAFT_SAVE_DELAY_MS } from "./draft-sync";
import type { DraftSync } from "./draft-sync";

const read = vi.fn<(sessionKey: string) => Promise<string>>();
const save = vi.fn<(sessionKey: string, text: string) => Promise<unknown>>();
const onSaveFailed = vi.fn<(error: unknown) => void>();

beforeEach(() => {
    vi.useFakeTimers();
    read.mockReset();
    save.mockReset().mockResolvedValue(undefined);
    onSaveFailed.mockReset();
});

afterEach(() => {
    vi.useRealTimers();
});

/** A draft sync fed by a composer map that each `type` call updates. */
function composer(): {
    sync: DraftSync;
    type: (key: string, text: string) => void;
} {
    const sync = createDraftSync({ read, save, onSaveFailed });
    let drafts: Record<string, string> = {};
    return {
        sync,
        type: (key, text) => {
            const next = { ...drafts, [key]: text };
            sync.follow(drafts, next);
            drafts = next;
        },
    };
}

it("saves the last text after a quiet period per key and empty text at once", async () => {
    const { type } = composer();

    type("s1", "h");
    type("s1", "hi");
    type("s2", "other");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS - 1);
    expect(save).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    type("s1", "hi!");
    type("s1", "");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);

    expect(save.mock.calls).toEqual([
        ["s1", "hi"],
        ["s2", "other"],
        ["s1", ""],
    ]);
});

it("clears keys missing from the next map and skips unchanged ones", async () => {
    const { sync } = composer();
    const drafts = { s1: "kept", s2: "dropped" };

    sync.follow(drafts, drafts);
    sync.follow(drafts, { s1: "kept" });
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);

    expect(save.mock.calls).toEqual([["s2", ""]]);
});

it("keeps the saves of one key in order behind a slow save", async () => {
    const first = Promise.withResolvers<undefined>();
    save.mockReturnValueOnce(first.promise);
    const { sync, type } = composer();

    type("s1", "first");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);
    type("s1", "");
    type("s2", "other");
    sync.flush();
    await vi.advanceTimersByTimeAsync(0);
    expect(save.mock.calls).toEqual([
        ["s1", "first"],
        ["s2", "other"],
    ]);

    first.resolve(undefined);
    await vi.advanceTimersByTimeAsync(0);
    expect(save.mock.calls.at(-1)).toEqual(["s1", ""]);
});

it("flushes waiting drafts at once", async () => {
    const { sync, type } = composer();

    type("", "new session");
    type("s1", "open session");
    sync.flush();
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);

    expect(save.mock.calls).toEqual([
        ["", "new session"],
        ["s1", "open session"],
    ]);
});

it("reads a key after its queued saves and yields to changes made during the read", async () => {
    const slowSave = Promise.withResolvers<undefined>();
    const slowRead = Promise.withResolvers<string>();
    save.mockReturnValueOnce(slowSave.promise);
    read.mockResolvedValueOnce("stored").mockReturnValueOnce(slowRead.promise);
    const { sync, type } = composer();

    type("s1", "x");
    type("s1", "");
    const afterSave = sync.load("s1");
    await vi.advanceTimersByTimeAsync(0);
    expect(read).not.toHaveBeenCalled();
    slowSave.resolve(undefined);
    expect(await afterSave).toBe("stored");
    type("s1", "stored");

    const duringChange = sync.load("s1");
    type("s1", "typed");
    slowRead.resolve("stale");
    expect(await duringChange).toBeNull();
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);

    expect(save.mock.calls).toEqual([
        ["s1", ""],
        ["s1", "typed"],
    ]);
});

it("reports a key's first failure until one of its saves succeeds and retries the failed text", async () => {
    const failure = new Error("offline");
    save.mockRejectedValue(failure);
    const { sync, type } = composer();

    type("s1", "a");
    type("s1", "");
    type("s1", "a");
    sync.flush();
    await vi.advanceTimersByTimeAsync(0);
    expect(onSaveFailed.mock.calls).toEqual([[failure]]);

    save.mockResolvedValueOnce(undefined).mockRejectedValueOnce(failure);
    type("s1", "ab");
    type("s1", "a");
    sync.flush();
    type("s1", "");
    await vi.advanceTimersByTimeAsync(0);

    expect(save.mock.calls.slice(2)).toEqual([
        ["s1", "a"],
        ["s1", ""],
    ]);
    expect(onSaveFailed.mock.calls).toEqual([[failure], [failure]]);
});
