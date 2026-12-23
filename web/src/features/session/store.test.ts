import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { Session } from "@/gen/wire/Session";
import type { SessionStatus } from "@/gen/wire/SessionStatus";
import { wireSession } from "@/testing/wire";

import { stopSessionStatusWatch, useSessionStore } from "./store";
import {
    createSession,
    markSessionSeen,
    markSessionTurnFinished,
    refreshSessions,
    setSessionActiveTurn,
    setViewingSession,
} from "./useSessions";

const rpc = vi.hoisted(() => ({
    listSessions: vi.fn<(req: object) => Promise<Session[]>>(),
    createSession: vi.fn<(req: object) => Promise<Session>>(),
    renameSession:
        vi.fn<(req: { id: string; title: string }) => Promise<Session>>(),
    deleteSession: vi.fn<(req: { id: string }) => Promise<void>>(),
    watchSessionStatuses:
        vi.fn<(signal: AbortSignal) => AsyncIterable<SessionStatus[]>>(),
}));

vi.mock("@/rpc/clients", () => ({
    sessionClient: {
        listSessions: rpc.listSessions,
        createSession: rpc.createSession,
        renameSession: rpc.renameSession,
        deleteSession: rpc.deleteSession,
    },
    agentClient: { watchSessionStatuses: rpc.watchSessionStatuses },
}));

function idleStream(signal?: AbortSignal): AsyncIterable<SessionStatus[]> {
    return {
        [Symbol.asyncIterator]() {
            return {
                next: () =>
                    new Promise((resolve) => {
                        if (signal?.aborted === true) {
                            resolve({ value: undefined, done: true });
                            return;
                        }
                        signal?.addEventListener(
                            "abort",
                            () => resolve({ value: undefined, done: true }),
                            { once: true },
                        );
                    }),
            };
        },
    };
}

const session = (
    id: string,
    title: string,
    updatedMs?: number,
    directory?: string,
    extra?: { activeMessageId?: string },
) =>
    wireSession({
        id,
        title,
        ...(updatedMs === undefined ? {} : { updatedAt: updatedMs }),
        ...(directory === undefined ? {} : { directory }),
        ...extra,
    });

const list = () => useSessionStore.getState().list;

beforeEach(async () => {
    stopSessionStatusWatch();
    vi.resetAllMocks();
    useSessionStore.setState(useSessionStore.getInitialState());
    rpc.watchSessionStatuses.mockImplementation((signal) => idleStream(signal));
    rpc.listSessions.mockResolvedValue([
        session("c1", "First", 5000, "C:\\work\\first", {
            activeMessageId: "m3",
        }),
        session("c2", ""),
    ]);
    await refreshSessions();
});

afterEach(() => {
    stopSessionStatusWatch();
    vi.useRealTimers();
});

it("loads the listed sessions as the engine returns them", () => {
    expect(useSessionStore.getState().loadState).toEqual({ status: "ready" });
    expect(list()).toEqual([
        session("c1", "First", 5000, "C:\\work\\first", {
            activeMessageId: "m3",
        }),
        session("c2", ""),
    ]);
    expect(rpc.watchSessionStatuses).toHaveBeenCalledOnce();
});

it("puts a created session first", async () => {
    rpc.createSession.mockResolvedValue(
        session("c3", "", 9000, "C:\\work\\new"),
    );

    await expect(createSession("C:\\work\\new")).resolves.toBe("c3");
    expect(rpc.createSession).toHaveBeenCalledWith({
        directory: "C:\\work\\new",
    });
    expect(list().map((c) => c.id)).toEqual(["c3", "c1", "c2"]);
    expect(list()[0]?.directory).toBe("C:\\work\\new");
});

it("replaces a renamed session in place", async () => {
    rpc.renameSession.mockResolvedValue(session("c2", "Second", 7000));

    await useSessionStore.getState().rename("c2", "Second");

    expect(rpc.renameSession).toHaveBeenCalledWith({
        id: "c2",
        title: "Second",
    });
    expect(list()[1]).toEqual(session("c2", "Second", 7000));
});

it("removes a deleted session and clears its markers", async () => {
    rpc.deleteSession.mockResolvedValue();
    markSessionTurnFinished("c1", "done", false);

    await useSessionStore.getState().delete("c1");

    expect(rpc.deleteSession).toHaveBeenCalledWith({ id: "c1" });
    expect(list().map((c) => c.id)).toEqual(["c2"]);
    expect(useSessionStore.getState().unseenDoneIds.has("c1")).toBe(false);
});

it("tracks active turns, unseen completions, errors, and seen state", () => {
    markSessionTurnFinished("c2", "done", false);
    expect(useSessionStore.getState().unseenDoneIds.has("c2")).toBe(true);
    expect(useSessionStore.getState().erroredIds.has("c2")).toBe(false);

    markSessionTurnFinished("c2", "done", false);
    expect(useSessionStore.getState().unseenDoneIds.has("c2")).toBe(true);

    setSessionActiveTurn("c2", "m9");
    expect(list()[1]?.activeMessageId).toBe("m9");
    expect(useSessionStore.getState().unseenDoneIds.has("c2")).toBe(false);

    markSessionTurnFinished("c2", "error", true);
    expect(list()[1]?.activeMessageId).toBeUndefined();
    expect(useSessionStore.getState().erroredIds.has("c2")).toBe(true);

    markSessionTurnFinished("c2", "error", false);
    expect(useSessionStore.getState().erroredIds.has("c2")).toBe(true);

    markSessionTurnFinished("c2", "done", true);
    expect(useSessionStore.getState().erroredIds.has("c2")).toBe(false);
    expect(useSessionStore.getState().unseenDoneIds.has("c2")).toBe(false);

    markSessionTurnFinished("c1", "error", false);
    markSessionSeen("c1");
    expect(useSessionStore.getState().erroredIds.has("c1")).toBe(false);

    setSessionActiveTurn("c1", undefined);
    expect(list()[0]?.activeMessageId).toBeUndefined();
});

it("applies live WatchSessionStatuses batches across viewing and background sessions", () => {
    const store = useSessionStore.getState();
    store.applyStatuses([]);

    setViewingSession("c1");
    expect(useSessionStore.getState().viewingId).toBe("c1");

    store.applyStatuses([
        {
            sessionId: "unknown",
            lastOutcome: {
                case: "error",
                value: { reason: "internal", detail: "" },
            },
            updatedAt: 0,
        },
        { sessionId: "c1", updatedAt: 8000, lastOutcome: { case: "done" } },
        { sessionId: "c2", activeMessageId: "m10", updatedAt: 9000 },
    ]);

    expect(list()[0]).toEqual(session("c1", "First", 8000, "C:\\work\\first"));
    expect(useSessionStore.getState().unseenDoneIds.has("c1")).toBe(false);
    expect(list()[1]).toEqual(
        session("c2", "", 9000, undefined, { activeMessageId: "m10" }),
    );

    setViewingSession(null);
    store.applyStatuses([
        { sessionId: "c2", lastOutcome: { case: "done" }, updatedAt: 0 },
    ]);
    expect(list()[1]?.activeMessageId).toBeUndefined();
    expect(useSessionStore.getState().unseenDoneIds.has("c2")).toBe(true);

    setViewingSession("c2");
    expect(useSessionStore.getState().unseenDoneIds.has("c2")).toBe(false);

    setViewingSession(null);
    store.applyStatuses([
        {
            sessionId: "c2",
            lastOutcome: {
                case: "error",
                value: { reason: "internal", detail: "" },
            },
            updatedAt: 0,
        },
    ]);
    expect(useSessionStore.getState().erroredIds.has("c2")).toBe(true);

    store.applyStatuses([
        { sessionId: "c2", activeMessageId: "m11", updatedAt: 0 },
    ]);
    expect(useSessionStore.getState().erroredIds.has("c2")).toBe(false);

    store.applyStatuses([
        { sessionId: "c2", lastOutcome: { case: "aborted" }, updatedAt: 0 },
    ]);
    expect(list()[1]?.activeMessageId).toBeUndefined();
    expect(useSessionStore.getState().erroredIds.has("c2")).toBe(false);
    expect(useSessionStore.getState().unseenDoneIds.has("c2")).toBe(false);
});

it("reconnects WatchSessionStatuses after transport drops, doubling the wait up to 10 s, and stops cleanly on abort", async () => {
    stopSessionStatusWatch();
    rpc.watchSessionStatuses.mockReset();
    vi.useFakeTimers();

    const dropped = {
        [Symbol.asyncIterator]: () => ({
            next: () => Promise.reject(new Error("dropped")),
        }),
    };
    rpc.watchSessionStatuses
        .mockReturnValueOnce(
            (async function* () {
                await Promise.resolve();
                yield [
                    { sessionId: "c2", activeMessageId: "m22", updatedAt: 0 },
                ];
            })(),
        )
        .mockImplementation(() => dropped);

    await refreshSessions();
    await vi.advanceTimersByTimeAsync(10);
    expect(list()[1]?.activeMessageId).toBe("m22");

    const advance = async (wait: number, calls: number) => {
        await vi.advanceTimersByTimeAsync(wait);
        expect(rpc.watchSessionStatuses).toHaveBeenCalledTimes(calls);
    };

    await advance(500, 2);
    await advance(1000, 3);
    await advance(2000, 4);
    await advance(4000, 5);
    await advance(8000, 6);
    await advance(10_000, 7);
    await advance(10_000, 8);

    stopSessionStatusWatch();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(rpc.watchSessionStatuses).toHaveBeenCalledTimes(8);
});

it("aborts in-flight status watch backoff immediately when stopped", async () => {
    stopSessionStatusWatch();
    rpc.watchSessionStatuses.mockClear();
    vi.useFakeTimers();

    rpc.watchSessionStatuses.mockImplementation(() => ({
        [Symbol.asyncIterator]: () => ({
            next: () => Promise.reject(new Error("down")),
        }),
    }));

    await refreshSessions();
    await Promise.resolve();
    stopSessionStatusWatch();
    await vi.advanceTimersByTimeAsync(5000);
    expect(rpc.watchSessionStatuses).toHaveBeenCalledOnce();
});

it("deduplicates concurrent refresh calls and transitions through error state on failure", async () => {
    rpc.listSessions.mockClear();
    const first = Promise.withResolvers<Session[]>();
    rpc.listSessions.mockReturnValueOnce(first.promise);

    const a = refreshSessions();
    const b = refreshSessions();
    expect(a).toBe(b);
    expect(rpc.listSessions).toHaveBeenCalledTimes(1);

    first.resolve([session("c9", "Fresh", 9000)]);
    await Promise.all([a, b]);
    expect(list().map((c) => c.id)).toEqual(["c9"]);

    const failure = new Error("offline");
    rpc.listSessions.mockRejectedValueOnce(failure);
    await refreshSessions();
    expect(useSessionStore.getState().loadState).toEqual({
        status: "error",
        error: failure,
    });

    rpc.listSessions.mockResolvedValueOnce([
        session("c10", "Recovered", 10_000),
    ]);
    await refreshSessions();
    expect(useSessionStore.getState().loadState).toEqual({ status: "ready" });
    expect(list().map((c) => c.id)).toEqual(["c10"]);
});
