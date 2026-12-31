import { expect, it, vi } from "vitest";

import type { SessionSettings } from "@/gen/wire/SessionSettings";

import { EMPTY_SESSION_SETTINGS } from "./session-request";
import { createSessionRequestSync } from "./session-request-sync";
import type { SessionRequestSaveOutcome } from "./session-request-sync";

const BUILTIN: SessionSettings = { webSearchMode: "builtin", params: {} };
const OFF: SessionSettings = { webSearchMode: "off", params: {} };

const setup = () => {
    const read = vi.fn<(key: string) => Promise<SessionSettings>>();
    const save =
        vi.fn<
            (
                key: string,
                settings: SessionSettings,
            ) => Promise<SessionRequestSaveOutcome>
        >();
    const onSaveFailed = vi.fn<(error: unknown) => void>();
    const sync = createSessionRequestSync({ read, save, onSaveFailed });
    return { read, save, onSaveFailed, sync };
};

it("serializes per-key edits and skips unchanged saves", async () => {
    const { save, sync } = setup();
    const first = Promise.withResolvers<SessionRequestSaveOutcome>();
    save.mockReturnValueOnce(first.promise).mockResolvedValueOnce("saved");

    sync.edit("s1", BUILTIN);
    sync.edit("s1", BUILTIN);
    sync.edit("s1", OFF);
    await Promise.resolve();
    expect(save).toHaveBeenCalledTimes(1);

    first.resolve("saved");
    await sync.settled("s1");
    expect(save.mock.calls).toEqual([
        ["s1", BUILTIN],
        ["s1", OFF],
    ]);
});

it("drops a stale load overtaken by a newer edit", async () => {
    const { read, save, sync } = setup();
    const pending = Promise.withResolvers<SessionSettings>();
    read.mockReturnValueOnce(pending.promise);
    save.mockResolvedValue("saved");

    const loading = sync.load("s1");
    sync.edit("s1", OFF);
    pending.resolve(BUILTIN);

    await expect(loading).resolves.toBeNull();
    await sync.settled("s1");
    expect(save).toHaveBeenCalledWith("s1", OFF);
});

it("ignores refused saves quietly and reports other failures once until recovery", async () => {
    const { save, onSaveFailed, sync } = setup();
    const err = new Error("disk full");
    save.mockResolvedValueOnce("refused")
        .mockRejectedValueOnce(err)
        .mockRejectedValueOnce(err)
        .mockResolvedValueOnce("saved");

    sync.edit("s1", BUILTIN);
    await sync.settled("s1");
    expect(onSaveFailed).not.toHaveBeenCalled();

    sync.edit("s1", BUILTIN);
    await sync.settled("s1");
    sync.edit("s1", OFF);
    await sync.settled("s1");
    expect(onSaveFailed).toHaveBeenCalledTimes(1);

    sync.edit("s1", EMPTY_SESSION_SETTINGS);
    await sync.settled("s1");
    expect(onSaveFailed).toHaveBeenCalledTimes(1);
});

it("adopts engine-stored settings without saving and forgets deleted sessions", async () => {
    const { read, save, sync } = setup();
    const pending = Promise.withResolvers<SessionSettings>();
    read.mockReturnValueOnce(pending.promise);

    sync.adopt("s1", BUILTIN);
    sync.edit("s1", BUILTIN);
    expect(save).not.toHaveBeenCalled();

    const loading = sync.load("s2");
    sync.forget("s2");
    pending.resolve(OFF);
    await expect(loading).resolves.toBeNull();
});
