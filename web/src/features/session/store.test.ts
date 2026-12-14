import { create } from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import {
    SessionStatusSchema,
    TurnOutcomeSchema,
    WatchSessionStatusesResponseSchema,
} from "@/gen/lemma/v1/agent_pb";
import type { WatchSessionStatusesResponse } from "@/gen/lemma/v1/agent_pb";
import { SessionSchema } from "@/gen/lemma/v1/session_pb";
import type { Session } from "@/gen/lemma/v1/session_pb";

import { stopSessionStatusWatch, useSessionStore } from "./store";
import {
    createSession,
    markSessionSeen,
    markSessionTurnFinished,
    refreshSessions,
    setSessionActiveTurn,
    setViewingSession,
} from "./useSessions";

interface Reply {
    session?: Session | undefined;
}

const rpc = vi.hoisted(() => ({
    listSessions: vi.fn<(req: object) => Promise<{ sessions: Session[] }>>(),
    createSession: vi.fn<(req: object) => Promise<Reply>>(),
    renameSession:
        vi.fn<(req: { id: string; title: string }) => Promise<Reply>>(),
    deleteSession: vi.fn<(req: { id: string }) => Promise<object>>(),
    watchSessionStatuses:
        vi.fn<
            (
                req: object,
                opts?: { signal?: AbortSignal },
            ) => AsyncIterable<WatchSessionStatusesResponse>
        >(),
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

function idleStream(
    signal?: AbortSignal,
): AsyncIterable<WatchSessionStatusesResponse> {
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
    create(SessionSchema, {
        id,
        title,
        ...(updatedMs === undefined
            ? {}
            : { updatedAt: timestampFromDate(new Date(updatedMs)) }),
        ...(directory === undefined ? {} : { directory }),
        ...extra,
    });

const list = () => useSessionStore.getState().list;

beforeEach(async () => {
    stopSessionStatusWatch();
    vi.resetAllMocks();
    useSessionStore.setState(useSessionStore.getInitialState());
    rpc.watchSessionStatuses.mockImplementation((_req, opts) =>
        idleStream(opts?.signal),
    );
    rpc.listSessions.mockResolvedValue({
        sessions: [
            session("c1", "First", 5000, "C:\\work\\first", {
                activeMessageId: "m3",
            }),
            session("c2", ""),
        ],
    });
    await refreshSessions();
});

afterEach(() => {
    stopSessionStatusWatch();
    vi.useRealTimers();
});

it("loads the list with update times, activeMessageId, and zero when unknown", () => {
    expect(useSessionStore.getState().loadState).toEqual({ status: "ready" });
    expect(list()).toEqual([
        {
            id: "c1",
            title: "First",
            updatedAtMs: 5000,
            directory: "C:\\work\\first",
            activeMessageId: "m3",
        },
        { id: "c2", title: "", updatedAtMs: 0 },
    ]);
    expect(rpc.watchSessionStatuses).toHaveBeenCalledOnce();
});

it("puts a created session first", async () => {
    rpc.createSession.mockResolvedValue({
        session: session("c3", "", 9000, "C:\\work\\new"),
    });

    await expect(createSession("C:\\work\\new")).resolves.toBe("c3");
    expect(rpc.createSession).toHaveBeenCalledWith({
        directory: "C:\\work\\new",
    });
    expect(list().map((c) => c.id)).toEqual(["c3", "c1", "c2"]);
    expect(list()[0]?.directory).toBe("C:\\work\\new");
});

it("fails a create the server answers without a session", async () => {
    rpc.createSession.mockResolvedValue({});

    await expect(createSession()).rejects.toThrow("no session in response");
    expect(rpc.createSession).toHaveBeenCalledWith({});
    expect(list()).toHaveLength(2);
});

it("replaces a renamed session in place", async () => {
    rpc.renameSession.mockResolvedValue({
        session: session("c2", "Second", 7000),
    });

    await useSessionStore.getState().rename("c2", "Second");

    expect(rpc.renameSession).toHaveBeenCalledWith({
        id: "c2",
        title: "Second",
    });
    expect(list()[1]).toEqual({ id: "c2", title: "Second", updatedAtMs: 7000 });
});

it("keeps the list when a rename returns no session", async () => {
    rpc.renameSession.mockResolvedValue({});

    await useSessionStore.getState().rename("c2", "Second");

    expect(list()[1]?.title).toBe("");
});

it("removes a deleted session and clears its markers", async () => {
    rpc.deleteSession.mockResolvedValue({});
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
        create(SessionStatusSchema, {
            sessionId: "unknown",
            lastOutcome: create(TurnOutcomeSchema, {
                kind: { case: "error", value: { message: "boom" } },
            }),
        }),
        create(SessionStatusSchema, {
            sessionId: "c1",
            updatedAt: timestampFromDate(new Date(8000)),
            lastOutcome: create(TurnOutcomeSchema, {
                kind: { case: "done", value: {} },
            }),
        }),
        create(SessionStatusSchema, {
            sessionId: "c2",
            activeMessageId: "m10",
            updatedAt: timestampFromDate(new Date(9000)),
        }),
    ]);

    expect(list()[0]).toEqual({
        id: "c1",
        title: "First",
        updatedAtMs: 8000,
        directory: "C:\\work\\first",
    });
    expect(useSessionStore.getState().unseenDoneIds.has("c1")).toBe(false);
    expect(list()[1]).toEqual({
        id: "c2",
        title: "",
        updatedAtMs: 9000,
        activeMessageId: "m10",
    });

    setViewingSession(null);
    store.applyStatuses([
        create(SessionStatusSchema, {
            sessionId: "c2",
            lastOutcome: create(TurnOutcomeSchema, {
                kind: { case: "done", value: {} },
            }),
        }),
    ]);
    expect(list()[1]?.activeMessageId).toBeUndefined();
    expect(useSessionStore.getState().unseenDoneIds.has("c2")).toBe(true);

    setViewingSession("c2");
    expect(useSessionStore.getState().unseenDoneIds.has("c2")).toBe(false);

    setViewingSession(null);
    store.applyStatuses([
        create(SessionStatusSchema, {
            sessionId: "c2",
            lastOutcome: create(TurnOutcomeSchema, {
                kind: { case: "error", value: { message: "failed" } },
            }),
        }),
    ]);
    expect(useSessionStore.getState().erroredIds.has("c2")).toBe(true);

    store.applyStatuses([
        create(SessionStatusSchema, {
            sessionId: "c2",
            activeMessageId: "m11",
        }),
    ]);
    expect(useSessionStore.getState().erroredIds.has("c2")).toBe(false);

    store.applyStatuses([
        create(SessionStatusSchema, {
            sessionId: "c2",
            lastOutcome: create(TurnOutcomeSchema, {
                kind: { case: "aborted", value: {} },
            }),
        }),
    ]);
    expect(list()[1]?.activeMessageId).toBeUndefined();
    expect(useSessionStore.getState().erroredIds.has("c2")).toBe(false);
    expect(useSessionStore.getState().unseenDoneIds.has("c2")).toBe(false);
});

it("reconnects WatchSessionStatuses after transport drops and stops cleanly on abort", async () => {
    stopSessionStatusWatch();
    rpc.watchSessionStatuses.mockReset();
    vi.useFakeTimers();

    rpc.watchSessionStatuses
        .mockReturnValueOnce(
            (async function* () {
                await Promise.resolve();
                yield create(WatchSessionStatusesResponseSchema, {
                    changed: [
                        create(SessionStatusSchema, {
                            sessionId: "c2",
                            activeMessageId: "m22",
                        }),
                    ],
                });
            })(),
        )
        .mockReturnValueOnce({
            [Symbol.asyncIterator]: () => ({
                next: () => Promise.reject(new Error("dropped")),
            }),
        })
        .mockImplementation((_req, opts) => idleStream(opts?.signal));

    await refreshSessions();
    await vi.advanceTimersByTimeAsync(10);
    expect(list()[1]?.activeMessageId).toBe("m22");

    await vi.advanceTimersByTimeAsync(500);
    expect(rpc.watchSessionStatuses).toHaveBeenCalledTimes(2);

    await vi.advanceTimersByTimeAsync(1000);
    expect(rpc.watchSessionStatuses).toHaveBeenCalledTimes(3);

    stopSessionStatusWatch();
    await vi.advanceTimersByTimeAsync(5000);
    expect(rpc.watchSessionStatuses).toHaveBeenCalledTimes(3);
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
    const first = Promise.withResolvers<{ sessions: Session[] }>();
    rpc.listSessions.mockReturnValueOnce(first.promise);

    const a = refreshSessions();
    const b = refreshSessions();
    expect(a).toBe(b);
    expect(rpc.listSessions).toHaveBeenCalledTimes(1);

    first.resolve({ sessions: [session("c9", "Fresh", 9000)] });
    await Promise.all([a, b]);
    expect(list().map((c) => c.id)).toEqual(["c9"]);

    const failure = new Error("offline");
    rpc.listSessions.mockRejectedValueOnce(failure);
    await refreshSessions();
    expect(useSessionStore.getState().loadState).toEqual({
        status: "error",
        error: failure,
    });

    rpc.listSessions.mockResolvedValueOnce({
        sessions: [session("c10", "Recovered", 10_000)],
    });
    await refreshSessions();
    expect(useSessionStore.getState().loadState).toEqual({ status: "ready" });
    expect(list().map((c) => c.id)).toEqual(["c10"]);
});
