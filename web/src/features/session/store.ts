import { create } from "zustand";

import type { Session } from "@/gen/wire/Session";
import type { SessionStatus } from "@/gen/wire/SessionStatus";
import { agentClient, sessionClient } from "@/rpc/clients";
import { abortableDelay } from "@/store/abortable-delay";
import { LOADING_STATE, READY_STATE, singleFlight } from "@/store/loaded-hook";
import type { LoadState } from "@/store/loaded-hook";
import {
    loadSurface,
    reconnectDelayMs,
    statusUpdateApplies,
} from "@/surface/surface";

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
    markSeen: (id: string) => void;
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
                const list = await sessionClient.listSessions();
                set({ list, loadState: READY_STATE });
                ensureStatusWatch();
            } catch (error) {
                set({ loadState: { status: "error", error } });
            }
        }),

        create: async (directory) => {
            const session = await sessionClient.createSession(
                directory === undefined ? {} : { directory },
            );
            set((s) => ({ list: [session, ...s.list] }));
            return session.id;
        },

        rename: async (id, title) => {
            const session = await sessionClient.renameSession({ id, title });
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
                    const activeId = status.activeMessageId;
                    const updated = { ...c, updatedAt: status.updatedAt };
                    if (activeId !== undefined) {
                        unseenDoneIds = withoutId(unseenDoneIds, c.id);
                        erroredIds = withoutId(erroredIds, c.id);
                        return { ...updated, activeMessageId: activeId };
                    }
                    switch (status.lastOutcome?.case) {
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

        markSeen: (id) => {
            set((s) => ({
                unseenDoneIds: withoutId(s.unseenDoneIds, id),
                erroredIds: withoutId(s.erroredIds, id),
            }));
        },
    };
});

/**
 * Delivers session statuses until `signal` aborts, reconnecting after every
 * break. The first batch of a connection repeats the latest status of each
 * session, so it is delivered without the statuses that already arrived.
 */
async function runStatusWatch(
    signal: AbortSignal,
    onBatch: (changed: readonly SessionStatus[]) => void,
): Promise<void> {
    await loadSurface();
    const arrivedAt = new Map<string, number>();
    let failures = 0;
    for (;;) {
        let isFirstBatch = true;
        try {
            // oxlint-disable-next-line no-await-in-loop -- the watch consumes one status stream before it reconnects
            for await (const batch of agentClient.watchSessionStatuses(
                signal,
            )) {
                failures = 0;
                const changed = isFirstBatch
                    ? batch.filter((status) =>
                          statusUpdateApplies(
                              arrivedAt.get(status.sessionId),
                              status,
                          ),
                      )
                    : batch;
                isFirstBatch = false;
                for (const { sessionId, updatedAt } of changed) {
                    arrivedAt.set(sessionId, updatedAt);
                }
                onBatch(changed);
            }
        } catch {}
        failures += 1;
        // oxlint-disable-next-line no-await-in-loop -- the watch waits out the backoff before it reconnects
        const waited = await abortableDelay(reconnectDelayMs(failures), signal);
        if (!waited) {
            return;
        }
    }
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
