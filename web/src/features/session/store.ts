import { create } from "zustand";

import type { SessionStatus } from "@/gen/lemma/v1/agent_pb";
import type { Session } from "@/gen/lemma/v1/session_pb";
import { agentClient, sessionClient } from "@/rpc/clients";
import { abortableDelay } from "@/store/abortable-delay";
import { LOADING_STATE, READY_STATE, singleFlight } from "@/store/loaded-hook";
import type { LoadState } from "@/store/loaded-hook";
import { reconnectDelayMs } from "@/store/reconnect-delay";

export interface SessionState {
    list: Session[];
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
                set({ list: res.sessions, loadState: READY_STATE });
                ensureStatusWatch();
            } catch (error) {
                set({ loadState: { status: "error", error } });
            }
        }),

        create: async (directory) => {
            const res = await sessionClient.createSession(
                directory === undefined ? {} : { directory },
            );
            const session = res.session;
            if (session === undefined) {
                throw new Error("no session in response");
            }
            set((s) => ({ list: [session, ...s.list] }));
            return session.id;
        },

        rename: async (id, title) => {
            const res = await sessionClient.renameSession({ id, title });
            const session = res.session;
            if (session === undefined) {
                return;
            }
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
                    const updated =
                        status.updatedAt === undefined
                            ? c
                            : { ...c, updatedAt: status.updatedAt };
                    if (activeId !== undefined) {
                        unseenDoneIds = withoutId(unseenDoneIds, c.id);
                        erroredIds = withoutId(erroredIds, c.id);
                        return { ...updated, activeMessageId: activeId };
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
                    return clearActiveMessage(updated);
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
    let failures = 0;
    for (;;) {
        try {
            // oxlint-disable-next-line no-await-in-loop -- the watch consumes one status stream before it reconnects
            for await (const res of agentClient.watchSessionStatuses(
                {},
                { signal },
            )) {
                failures = 0;
                onBatch(res.changed);
            }
            failures += 1;
        } catch {
            failures += 1;
        }
        // oxlint-disable-next-line no-await-in-loop -- the watch waits out the backoff before it reconnects
        const waited = await abortableDelay(reconnectDelayMs(failures), signal);
        if (!waited) {
            return;
        }
    }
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

function clearActiveMessage(session: Session): Session {
    const { activeMessageId: _, ...rest } = session;
    return rest;
}
