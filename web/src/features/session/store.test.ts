import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ListDirectoriesReply } from "@/gen/wire/ListDirectoriesReply";
import type { Session } from "@/gen/wire/Session";
import type { SessionListFrame } from "@/gen/wire/SessionListFrame";
import type { FollowedSessionEvent } from "@/store/followed-session-event";
import { readyValue } from "@/store/loaded-hook";
import { frameSource, listing, rpcFailure } from "@/testing/engine";
import type { FrameSource } from "@/testing/engine";
import { wireSession, wireSessionListFrame } from "@/testing/wire";

import { subscribeDeletedSessions } from "./session-followers";
import {
    createSession,
    followSession,
    listDirectories,
    refreshSessions,
    setSessionDirectories,
    setViewingSession,
    stopSessionWatch,
    useSessionStore,
} from "./store";

const rpc = vi.hoisted(() => ({
    watchSessions:
        vi.fn<(signal: AbortSignal) => AsyncIterable<SessionListFrame>>(),
    createSession: vi.fn<(req: object) => Promise<Session>>(),
    setSessionDirectories: vi.fn<(req: object) => Promise<Session>>(),
    listDirectories:
        vi.fn<
            (req: object, signal: AbortSignal) => Promise<ListDirectoriesReply>
        >(),
    renameSession:
        vi.fn<(req: { id: string; title: string }) => Promise<Session>>(),
    deleteSession: vi.fn<(req: { id: string }) => Promise<void>>(),
    releaseControl: vi.fn<(req: { sessionId: string }) => Promise<void>>(),
}));

vi.mock("@/rpc/clients", () => ({ sessionClient: rpc }));

const C1 = wireSession({
    id: "c1",
    title: "First",
    updatedAt: 5000,
    directories: ["C:\\work\\first"],
    activeMessageId: "m3",
});
const C2 = wireSession({ id: "c2", updatedAt: 4000, control: "free" });

const ended = (session: Session, endedAt: number): Session => {
    const { activeMessageId: _, ...idle } = session;
    return {
        ...idle,
        updatedAt: endedAt,
        lastRun: { outcome: { case: "done" }, endedAt },
    };
};

const state = () => useSessionStore.getState();
const list = () => readyValue(state().data) ?? [];
const markers = () => list().map(({ session, marker }) => [session.id, marker]);

const watchNext = (): FrameSource<SessionListFrame> => {
    const source = frameSource<SessionListFrame>();
    rpc.watchSessions.mockImplementationOnce(source.watch);
    return source;
};

const baseline = (...sessions: Session[]) =>
    wireSessionListFrame(sessions, { reset: true });

/** Lists `C1` and `C2` and returns the source of further frames. */
const listBoth = async (): Promise<FrameSource<SessionListFrame>> => {
    const source = watchNext();
    source.push(baseline(C1, C2));
    await refreshSessions();
    return source;
};

beforeEach(() => {
    stopSessionWatch();
    vi.resetAllMocks();
    useSessionStore.setState(useSessionStore.getInitialState());
    rpc.watchSessions.mockImplementation(listing());
    rpc.releaseControl.mockResolvedValue();
});

afterEach(() => {
    stopSessionWatch();
    vi.useRealTimers();
});

describe("list", () => {
    it("loads the first frame and follows the later ones over one watch", async () => {
        const source = await listBoth();
        expect(state().data.status).toBe("ready");
        expect(list()).toEqual([
            { session: C1, marker: "running" },
            { session: C2 },
        ]);

        source.push(
            wireSessionListFrame([wireSession({ id: "c3", updatedAt: 9000 })], {
                deleted: ["c1"],
            }),
        );
        await vi.waitFor(() => {
            expect(list().map(({ session }) => session.id)).toEqual([
                "c3",
                "c2",
            ]);
        });
        await refreshSessions();
        expect(rpc.watchSessions).toHaveBeenCalledOnce();
    });

    it("marks an ended run until its session is viewed", async () => {
        const source = await listBoth();
        setViewingSession("c2");

        source.push(wireSessionListFrame([ended(C1, 6000), ended(C2, 6000)]));
        await vi.waitFor(() => {
            expect(markers()).toEqual([
                ["c2", undefined],
                ["c1", "finished"],
            ]);
        });
        setViewingSession("c1");

        expect(state().viewingId).toBe("c1");
        expect(markers()).toEqual([
            ["c2", undefined],
            ["c1", undefined],
        ]);
    });

    it("keeps the session viewed before the list loaded unmarked", async () => {
        setViewingSession("c1");
        const source = await listBoth();

        source.push(wireSessionListFrame([ended(C1, 6000)]));

        await vi.waitFor(() => {
            expect(markers()).toEqual([
                ["c1", undefined],
                ["c2", undefined],
            ]);
        });
    });

    it("reconnects after every break, doubling the wait up to 10 s, and marks what ended meanwhile", async () => {
        const source = await listBoth();
        vi.useFakeTimers();
        rpc.watchSessions.mockImplementation((signal) => {
            const broken = frameSource<SessionListFrame>();
            broken.fail(new Error("dropped"));
            return broken.watch(signal);
        });
        source.end();
        await vi.advanceTimersByTimeAsync(0);

        let calls = 1;
        for (const wait of [500, 1000, 2000, 4000, 8000, 10_000, 10_000]) {
            // oxlint-disable-next-line no-await-in-loop -- each wait begins once the one before it ended
            await vi.advanceTimersByTimeAsync(wait - 1);
            expect(rpc.watchSessions).toHaveBeenCalledTimes(calls);
            // oxlint-disable-next-line no-await-in-loop -- each wait begins once the one before it ended
            await vi.advanceTimersByTimeAsync(1);
            calls += 1;
            expect(rpc.watchSessions).toHaveBeenCalledTimes(calls);
        }
        expect(state().data.status).toBe("ready");

        watchNext().push(baseline(ended(C1, 7000)));
        await vi.advanceTimersByTimeAsync(10_000);
        expect(markers()).toEqual([["c1", "finished"]]);

        stopSessionWatch();
        await vi.advanceTimersByTimeAsync(60_000);
        expect(rpc.watchSessions).toHaveBeenCalledTimes(calls + 1);
    });

    it("reports a failed start, starts again at once on refresh, and shares one start", async () => {
        const failure = new Error("offline");
        watchNext().fail(failure);
        await refreshSessions();
        expect(state().data).toEqual({ status: "error", error: failure });

        watchNext().push(baseline(C2));
        const first = refreshSessions();
        expect(refreshSessions()).toBe(first);
        expect(state().data).toEqual({ status: "loading" });
        await first;

        expect(state().data.status).toBe("ready");
        expect(list()).toEqual([{ session: C2 }]);
        expect(rpc.watchSessions).toHaveBeenCalledTimes(2);
    });

    it("recovers from a failed start on its own", async () => {
        watchNext().fail(new Error("offline"));
        await refreshSessions();
        watchNext().push(baseline(C2));

        await vi.waitFor(() => {
            expect(state().data.status).toBe("ready");
        });
        expect(list()).toEqual([{ session: C2 }]);
    });
});

describe("changes", () => {
    it("returns the id of a created session", async () => {
        rpc.createSession.mockResolvedValue(wireSession({ id: "c3" }));

        const bound = ["C:\\work\\docs", "C:\\work\\new"];
        const settings = { webSearchMode: "off" as const, params: {} };
        await expect(createSession(bound)).resolves.toBe("c3");
        await expect(createSession([], settings)).resolves.toBe("c3");

        expect(rpc.createSession.mock.calls).toEqual([
            [{ directories: bound }],
            [{ directories: [], settings }],
        ]);
    });

    it("binds a session to other directories and reports a refusal", async () => {
        const refused = rpcFailure("session_busy");
        rpc.setSessionDirectories
            .mockResolvedValueOnce(C1)
            .mockRejectedValueOnce(refused);

        await setSessionDirectories("c1", ["/work/a", "/work/b"]);
        await expect(setSessionDirectories("c1", [])).rejects.toBe(refused);

        expect(rpc.setSessionDirectories.mock.calls).toEqual([
            [{ sessionId: "c1", directories: ["/work/a", "/work/b"] }],
            [{ sessionId: "c1", directories: [] }],
        ]);
    });

    it("frees a session nobody controlled right behind its rename", async () => {
        await listBoth();
        const order: string[] = [];
        rpc.renameSession.mockImplementation(({ id }) => {
            order.push(`rename ${id}`);
            return Promise.resolve(wireSession({ id }));
        });
        rpc.releaseControl.mockImplementation(({ sessionId }) => {
            order.push(`release ${sessionId}`);
            return Promise.reject(rpcFailure("internal"));
        });

        await state().rename("c1", "Mine");
        await state().rename("c2", "Free");

        expect(order).toEqual(["rename c1", "rename c2", "release c2"]);
    });

    it("reports a refused rename and a refused deletion", async () => {
        await listBoth();
        const refused = rpcFailure("session_controlled_elsewhere");
        rpc.renameSession.mockRejectedValue(refused);
        rpc.deleteSession.mockRejectedValue(refused);

        await expect(state().rename("c2", "Other")).rejects.toBe(refused);
        await expect(state().delete("c2")).rejects.toBe(refused);
    });
});

describe("listDirectories", () => {
    it("lists a path, or the start place without one", async () => {
        const reply = { current: "/work", parent: "/", entries: [] };
        rpc.listDirectories.mockResolvedValue(reply);
        const { signal } = new AbortController();

        await expect(listDirectories("/work", signal)).resolves.toBe(reply);
        await listDirectories(undefined, signal);

        expect(rpc.listDirectories.mock.calls).toEqual([
            [{ path: "/work" }, signal],
            [{}, signal],
        ]);
    });
});

describe("followSession", () => {
    it("delivers the listed row and each new row of one session until unfollowed", async () => {
        const source = await listBoth();
        const onEvent = vi.fn<(event: FollowedSessionEvent) => void>();
        const unfollow = followSession("c2", onEvent);
        expect(onEvent).toHaveBeenCalledExactlyOnceWith({
            case: "updated",
            session: C2,
        });

        const typed = { ...C2, draft: "typed elsewhere" };
        source.push(
            wireSessionListFrame([{ ...C1, title: "Renamed" }]),
            wireSessionListFrame([typed]),
        );
        await vi.waitFor(() => {
            expect(onEvent).toHaveBeenCalledTimes(2);
        });
        expect(onEvent).toHaveBeenLastCalledWith({
            case: "updated",
            session: typed,
        });

        unfollow();
        source.push(wireSessionListFrame([C2]));
        await vi.waitFor(() => {
            expect(list()[1]?.session).toEqual(C2);
        });
        expect(onEvent).toHaveBeenCalledTimes(2);
    });
});

describe("deletions", () => {
    it("tells the followers of a deleted session and every deletion listener", async () => {
        const source = await listBoth();
        const onFirst = vi.fn<(event: FollowedSessionEvent) => void>();
        const onSecond = vi.fn<(event: FollowedSessionEvent) => void>();
        const onDeleted = vi.fn<(ids: readonly string[]) => void>();
        const stops = [
            followSession("c1", onFirst),
            followSession("c2", onSecond),
            subscribeDeletedSessions(onDeleted),
        ];
        onSecond.mockClear();

        source.push(
            wireSessionListFrame([C2]),
            wireSessionListFrame([], { deleted: ["c1", "unlisted"] }),
        );
        await vi.waitFor(() => {
            expect(onDeleted).toHaveBeenCalledOnce();
        });

        expect(onDeleted).toHaveBeenCalledWith(["c1", "unlisted"]);
        expect(onFirst).toHaveBeenLastCalledWith({ case: "deleted" });
        expect(onSecond.mock.calls).toEqual([
            [{ case: "updated", session: C2 }],
        ]);

        for (const stop of stops) {
            stop();
        }
        source.push(wireSessionListFrame([], { deleted: ["c2"] }));
        await vi.waitFor(() => {
            expect(list()).toEqual([]);
        });
        expect(onDeleted).toHaveBeenCalledOnce();
        expect(onSecond).toHaveBeenCalledOnce();
    });

    it("reports sessions missing from a reconnect reset frame as deleted without firing on initial load", async () => {
        const onDeleted = vi.fn<(ids: readonly string[]) => void>();
        const stopDeleted = subscribeDeletedSessions(onDeleted);
        const source = await listBoth();
        expect(onDeleted).not.toHaveBeenCalled();

        const onFirst = vi.fn<(event: FollowedSessionEvent) => void>();
        const onSecond = vi.fn<(event: FollowedSessionEvent) => void>();
        const stopFirst = followSession("c1", onFirst);
        const stopSecond = followSession("c2", onSecond);
        onSecond.mockClear();

        source.push(wireSessionListFrame([C2], { reset: true }));
        await vi.waitFor(() => {
            expect(onDeleted).toHaveBeenCalledOnce();
        });

        expect(onDeleted).toHaveBeenCalledWith(["c1"]);
        expect(onFirst).toHaveBeenLastCalledWith({ case: "deleted" });
        expect(onSecond.mock.calls).toEqual([
            [{ case: "updated", session: C2 }],
        ]);
        stopFirst();
        stopSecond();
        stopDeleted();
    });
});
