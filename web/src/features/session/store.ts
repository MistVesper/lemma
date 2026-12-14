import { timestampDate } from "@bufbuild/protobuf/wkt";
import { create } from "zustand";

import type { SessionStatus } from "@/gen/lemma/v1/agent_pb";
import type { Session } from "@/gen/lemma/v1/session_pb";
import { agentClient, sessionClient } from "@/rpc/clients";
import { LOADING_STATE, READY_STATE, singleFlight } from "@/store/loaded-hook";
import type { LoadState } from "@/store/loaded-hook";

import type { SessionSummary } from "./grouping";

const MAX_BACKOFF_MS = 5000;
const BASE_BACKOFF_MS = 500;

export interface SessionState {
    list: SessionSummary[];
    loadState: LoadState;
    viewingId: string | null;
    unseenDoneIds: Set<string>;
    erroredIds: Set<string>;
    refresh: () => Promise<void>;
    create: (directory?: string) => Promise<string>;
    rename: (id: string, title: string) => Promise<void>;
    delete: (id: string) => Promise<void>;
    setViewing: (id: string | null) => void;
    applyStatuses: (changed: readonly SessionStatus[]) => void;
    markTurnFinished: (
        id: string,
        status: "done" | "error",
        isViewing: boolean,
    ) => void;
    markSeen: (id: string) => void;
    setActiveTurn: (id: string, activeMessageId: string | undefined) => void;
}

let statusWatchController: AbortController | null = null;

/** Stops the background `WatchSessionStatuses` stream if active. */
export function stopSessionStatusWatch(): void {
    statusWatchController?.abort();
    statusWatchController = null;
}

export const useSessionStore = create<SessionState>()((set, get) => {
    const ensureStatusWatch = () => {
        if (statusWatchController !== null) {
            return;
        }
        const controller = new AbortController();
        statusWatchController = controller;
        void runStatusWatch(controller.signal, (changed) => {
            get().applyStatuses(changed);
        });
    };

    return {
        list: [],
        loadState: LOADING_STATE,
        viewingId: null,
        unseenDoneIds: new Set(),
        erroredIds: new Set(),

        refresh: singleFlight(async () => {
            if (get().loadState.status === "error") {
                set({ loadState: LOADING_STATE });
            }
            try {
                const res = await sessionClient.listSessions({});
                set({
                    list: res.sessions.map(toSummary),
                    loadState: READY_STATE,
                });
                ensureStatusWatch();
            } catch (error) {
                set({ loadState: { status: "error", error } });
            }
        }),

        create: async (directory) => {
            const res = await sessionClient.createSession(
                directory === undefined ? {} : { directory },
            );
            if (res.session === undefined) {
                throw new Error("no session in response");
            }
            const session = toSummary(res.session);
            set((s) => ({ list: [session, ...s.list] }));
            return session.id;
        },

        rename: async (id, title) => {
            const res = await sessionClient.renameSession({ id, title });
            if (res.session === undefined) {
                return;
            }
            const session = toSummary(res.session);
            set((s) => ({
                list: s.list.map((c) => (c.id === id ? session : c)),
            }));
        },

        delete: async (id) => {
            await sessionClient.deleteSession({ id });
            set((s) => ({
                list: s.list.filter((c) => c.id !== id),
                unseenDoneIds: withoutId(s.unseenDoneIds, id),
                erroredIds: withoutId(s.erroredIds, id),
            }));
        },

        setViewing: (id) => {
            set((s) =>
                id === null
                    ? { viewingId: null }
                    : {
                          viewingId: id,
                          unseenDoneIds: withoutId(s.unseenDoneIds, id),
                          erroredIds: withoutId(s.erroredIds, id),
                      },
            );
        },

        applyStatuses: (changed) => {
            if (changed.length === 0) {
                return;
            }
            set((s) => {
                const byId = new Map(
                    changed.map((item) => [item.sessionId, item]),
                );
                let unseenDoneIds = s.unseenDoneIds;
                let erroredIds = s.erroredIds;
                const list = s.list.map((c) => {
                    const status = byId.get(c.id);
                    if (status === undefined) {
                        return c;
                    }
                    const activeId = nonEmpty(status.activeMessageId);
                    const updatedAtMs =
                        status.updatedAt === undefined
                            ? c.updatedAtMs
                            : timestampDate(status.updatedAt).getTime();
                    if (activeId !== undefined) {
                        unseenDoneIds = withoutId(unseenDoneIds, c.id);
                        erroredIds = withoutId(erroredIds, c.id);
                        return { ...c, updatedAtMs, activeMessageId: activeId };
                    }
                    switch (status.lastOutcome?.kind.case) {
                        case "error":
                            erroredIds = withId(erroredIds, c.id);
                            unseenDoneIds = withoutId(unseenDoneIds, c.id);
                            break;
                        case "done":
                            erroredIds = withoutId(erroredIds, c.id);
                            unseenDoneIds =
                                s.viewingId === c.id
                                    ? withoutId(unseenDoneIds, c.id)
                                    : withId(unseenDoneIds, c.id);
                            break;
                        default:
                            break;
                    }
                    return clearActiveMessage({ ...c, updatedAtMs });
                });
                return { list, unseenDoneIds, erroredIds };
            });
        },

        markTurnFinished: (id, status, isViewing) => {
            set((s) => ({
                list: s.list.map((c) =>
                    c.id === id ? clearActiveMessage(c) : c,
                ),
                erroredIds:
                    status === "error"
                        ? withId(s.erroredIds, id)
                        : withoutId(s.erroredIds, id),
                unseenDoneIds:
                    status === "done" && !isViewing
                        ? withId(s.unseenDoneIds, id)
                        : withoutId(s.unseenDoneIds, id),
            }));
        },

        markSeen: (id) => {
            set((s) => ({
                unseenDoneIds: withoutId(s.unseenDoneIds, id),
                erroredIds: withoutId(s.erroredIds, id),
            }));
        },

        setActiveTurn: (id, activeMessageId) => {
            const active = nonEmpty(activeMessageId);
            set((s) => ({
                list: s.list.map((c) =>
                    c.id === id
                        ? active === undefined
                            ? clearActiveMessage(c)
                            : { ...c, activeMessageId: active }
                        : c,
                ),
                ...(active === undefined
                    ? {}
                    : {
                          unseenDoneIds: withoutId(s.unseenDoneIds, id),
                          erroredIds: withoutId(s.erroredIds, id),
                      }),
            }));
        },
    };
});

async function runStatusWatch(
    signal: AbortSignal,
    onBatch: (changed: readonly SessionStatus[]) => void,
): Promise<void> {
    const step = async (failures: number): Promise<void> => {
        let nextFailures = failures;
        try {
            for await (const res of agentClient.watchSessionStatuses(
                {},
                { signal },
            )) {
                nextFailures = 0;
                onBatch(res.changed);
            }
            nextFailures += 1;
        } catch {
            nextFailures += 1;
        }
        const waited = await abortableDelay(
            Math.min(BASE_BACKOFF_MS * nextFailures, MAX_BACKOFF_MS),
            signal,
        );
        if (waited) {
            await step(nextFailures);
        }
    };
    await step(0);
}

function abortableDelay(ms: number, signal: AbortSignal): Promise<boolean> {
    if (signal.aborted) {
        return Promise.resolve(false);
    }
    return new Promise((resolve) => {
        const onAbort = () => {
            clearTimeout(timer);
            resolve(false);
        };
        const timer = setTimeout(() => {
            signal.removeEventListener("abort", onAbort);
            resolve(true);
        }, ms);
        signal.addEventListener("abort", onAbort, { once: true });
    });
}

function nonEmpty(value: string | undefined): string | undefined {
    return value === undefined || value === "" ? undefined : value;
}

function withoutId(set: Set<string>, id: string): Set<string> {
    if (!set.has(id)) {
        return set;
    }
    const next = new Set(set);
    next.delete(id);
    return next;
}

function withId(set: Set<string>, id: string): Set<string> {
    return set.has(id) ? set : new Set([...set, id]);
}

function clearActiveMessage(session: SessionSummary): SessionSummary {
    const { activeMessageId: _, ...rest } = session;
    return rest;
}

function toSummary(c: Session): SessionSummary {
    const active = nonEmpty(c.activeMessageId);
    const dir = nonEmpty(c.directory);
    return {
        id: c.id,
        title: c.title,
        updatedAtMs:
            c.updatedAt === undefined
                ? 0
                : timestampDate(c.updatedAt).getTime(),
        ...(dir === undefined ? {} : { directory: dir }),
        ...(active === undefined ? {} : { activeMessageId: active }),
    };
}
