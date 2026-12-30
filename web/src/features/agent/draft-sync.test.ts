import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { createDraftSync, DRAFT_SAVE_DELAY_MS } from "./draft-sync";
import type { DraftSaveOutcome } from "./draft-sync";

const read = vi.fn<(sessionKey: string) => Promise<string>>();
const save =
    vi.fn<(sessionKey: string, text: string) => Promise<DraftSaveOutcome>>();
const onSaveFailed = vi.fn<(error: unknown) => void>();

const createSync = () => createDraftSync({ read, save, onSaveFailed });

beforeEach(() => {
    vi.useFakeTimers();
    read.mockReset();
    save.mockReset().mockResolvedValue("saved");
    onSaveFailed.mockReset();
});

afterEach(() => {
    vi.useRealTimers();
});

it("saves the last text after a quiet period per key and empty text at once", async () => {
    const sync = createSync();

    sync.edit("s1", "h");
    sync.edit("s1", "hi");
    sync.edit("s2", "other");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS - 1);
    expect(save).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    sync.edit("s1", "hi!");
    sync.edit("s1", "");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);

    expect(save.mock.calls).toEqual([
        ["s1", "hi"],
        ["s2", "other"],
        ["s1", ""],
    ]);
});

it("skips a change back to the stored text", async () => {
    const sync = createSync();

    sync.adopt("s1", "stored");
    sync.edit("s1", "stored, longer");
    sync.edit("s1", "stored");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);

    expect(save).not.toHaveBeenCalled();
});

it("keeps the saves of one key in order behind a slow save", async () => {
    const first = Promise.withResolvers<DraftSaveOutcome>();
    save.mockReturnValueOnce(first.promise);
    const sync = createSync();

    sync.edit("s1", "first");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);
    sync.edit("s1", "");
    sync.edit("s2", "other");
    sync.flush();
    await vi.advanceTimersByTimeAsync(0);
    expect(save.mock.calls).toEqual([
        ["s1", "first"],
        ["s2", "other"],
    ]);

    first.resolve("saved");
    await vi.advanceTimersByTimeAsync(0);
    expect(save.mock.calls.at(-1)).toEqual(["s1", ""]);
});

it("flushes waiting drafts at once and drops canceled ones", async () => {
    const sync = createSync();

    sync.edit("", "new session");
    sync.edit("s1", "open session");
    sync.edit("s2", "canceled");
    sync.cancel("s2");
    sync.flush();
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);

    expect(save.mock.calls).toEqual([
        ["", "new session"],
        ["s1", "open session"],
    ]);
});

it("reads a key after its queued saves and yields to changes made during the read", async () => {
    const slowSave = Promise.withResolvers<DraftSaveOutcome>();
    const slowRead = Promise.withResolvers<string>();
    save.mockReturnValueOnce(slowSave.promise);
    read.mockResolvedValueOnce("stored").mockReturnValueOnce(slowRead.promise);
    const sync = createSync();

    sync.edit("s1", "x");
    sync.edit("s1", "");
    const afterSave = sync.load("s1");
    await vi.advanceTimersByTimeAsync(0);
    expect(read).not.toHaveBeenCalled();
    slowSave.resolve("saved");
    expect(await afterSave).toBe("stored");
    sync.edit("s1", "stored");

    const duringChange = sync.load("s1");
    sync.edit("s1", "typed");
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
    const sync = createSync();

    sync.edit("s1", "a");
    sync.edit("s1", "");
    sync.edit("s1", "a");
    sync.flush();
    await vi.advanceTimersByTimeAsync(0);
    expect(onSaveFailed.mock.calls).toEqual([[failure]]);

    save.mockResolvedValueOnce("saved").mockRejectedValueOnce(failure);
    sync.edit("s1", "ab");
    sync.edit("s1", "a");
    sync.flush();
    sync.edit("s1", "");
    await vi.advanceTimersByTimeAsync(0);

    expect(save.mock.calls.slice(2)).toEqual([
        ["s1", "a"],
        ["s1", ""],
    ]);
    expect(onSaveFailed.mock.calls).toEqual([[failure], [failure]]);
});

it("sends a refused text again without reporting the refusal", async () => {
    save.mockResolvedValueOnce("refused");
    const sync = createSync();

    sync.edit("s1", "mine");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);
    sync.edit("s1", "mine");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);
    sync.edit("s1", "mine");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);

    expect(save.mock.calls).toEqual([
        ["s1", "mine"],
        ["s1", "mine"],
    ]);
    expect(onSaveFailed).not.toHaveBeenCalled();
});

it("keeps the text adopted while a save of an earlier one was refused", async () => {
    const refused = Promise.withResolvers<DraftSaveOutcome>();
    save.mockReturnValueOnce(refused.promise);
    const sync = createSync();

    sync.edit("s1", "mine");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);
    sync.edit("s1", "mine, longer");
    sync.adopt("s1", "theirs");
    refused.resolve("refused");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);
    sync.edit("s1", "theirs");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);

    expect(save).toHaveBeenCalledExactlyOnceWith("s1", "mine");
});

it("forgets a key with its waiting, queued, and failing saves", async () => {
    const sending = Promise.withResolvers<DraftSaveOutcome>();
    save.mockReturnValueOnce(sending.promise);
    const sync = createSync();

    sync.edit("s1", "sent");
    sync.flush();
    await vi.advanceTimersByTimeAsync(0);
    sync.edit("s1", "queued");
    sync.flush();
    const loading = sync.load("s1");
    sync.edit("s1", "waiting");
    sync.forget("s1");
    sending.reject(new Error("not found"));
    read.mockResolvedValueOnce("");
    await vi.advanceTimersByTimeAsync(DRAFT_SAVE_DELAY_MS);

    expect(await loading).toBeNull();
    expect(save).toHaveBeenCalledExactlyOnceWith("s1", "sent");
    expect(onSaveFailed).not.toHaveBeenCalled();
});
