import { create } from "zustand";

import type { ListedSession } from "@/gen/surface/ListedSession";
import type { ListDirectoriesReply } from "@/gen/wire/ListDirectoriesReply";
import type { Session } from "@/gen/wire/Session";
import type { SessionListFrame } from "@/gen/wire/SessionListFrame";
import type { SessionSettings } from "@/gen/wire/SessionSettings";
import type { Workspace } from "@/gen/wire/Workspace";
import { sessionClient } from "@/rpc/clients";
import { abortableDelay } from "@/store/abortable-delay";
import type { FollowedSessionEvent } from "@/store/followed-session-event";
import {
    createLoadedHook,
    loadFailed,
    LOADING,
    mapReady,
    ready,
    readyValue,
    singleFlight,
} from "@/store/loaded-hook";
import type { Loadable } from "@/store/loaded-hook";
import { createSessionList, reconnectDelayMs } from "@/surface/surface";
import type { SessionListHandle } from "@/surface/surface";
import { loadSurface } from "@/surface/surface-module";

import { addFollower, deliverFrame } from "./session-followers";
import { withWorkspace } from "./workspace-list";

interface SessionState {
    /** The listed sessions, most recently updated first. */
    data: Loadable<ListedSession[]>;
    viewingId: string | null;
    /**
     * Starts listing the sessions, or starts again after a failure; resolves
     * once they are listed or listing failed. A started list stays up to date.
     */
    refresh: () => Promise<void>;
    create: (
        directories: string[],
        settings?: SessionSettings,
    ) => Promise<string>;
    /** Binds session `id` to `directories` in place of the bound ones. */
    setDirectories: (id: string, directories: string[]) => Promise<void>;
    /** Renames session `id`, which stays free if no client controls it. */
    rename: (id: string, title: string) => Promise<void>;
    delete: (id: string) => Promise<void>;
    setViewing: (id: string | null) => void;
}

interface WorkspaceState {
    /** The workspaces as last listed, sorted by name regardless of case. */
    data: Loadable<Workspace[]>;
    /** Lists the workspaces again; the listed ones stay available meanwhile. */
    refresh: () => Promise<void>;
    /** Creates an empty workspace; the engine trims and checks its name. */
    create: (name: string) => Promise<Workspace>;
    /**
     * Deletes a workspace with every file in it; the engine refuses it while a
     * session is bound to it.
     */
    delete: (name: string) => Promise<void>;
}

interface SessionWatch {
    stopping: AbortController;
    list: SessionListHandle;
}

let sessionWatch: SessionWatch | null = null;

/** Stops the background `WatchSessions` stream if active. */
export function stopSessionWatch(): void {
    sessionWatch?.stopping.abort();
    sessionWatch?.list.destroy();
    sessionWatch = null;
}

export const useSessionStore = create<SessionState>()((set, get) => ({
    data: LOADING,
    viewingId: null,

    refresh: singleFlight(async () => {
        if (get().data.status === "ready") {
            return;
        }
        stopSessionWatch();
        set({ data: LOADING });
        await loadSurface();
        const stopping = new AbortController();
        const list = createSessionList();
        sessionWatch = { stopping, list };
        list.select(get().viewingId);

        const started = Promise.withResolvers<null>();
        stopping.signal.addEventListener("abort", () => started.resolve(null));
        void watchSessions(
            stopping.signal,
            (frame) => {
                const previous = readyValue(get().data);
                set({ data: ready(list.apply(frame)) });
                started.resolve(null);
                deliverFrame(frame, previous);
            },
            (error) => {
                if (get().data.status !== "ready") {
                    set({ data: loadFailed(error) });
                }
                started.resolve(null);
            },
        );
        await started.promise;
    }),

    create: async (directories, settings) => {
        const params =
            settings === undefined
                ? { directories }
                : { directories, settings };
        return (await sessionClient.createSession(params)).id;
    },

    setDirectories: async (id, directories) => {
        await sessionClient.setSessionDirectories({
            sessionId: id,
            directories,
        });
    },

    rename: async (id, title) => {
        const renamed = sessionClient.renameSession({ id, title });
        if (listedSession(id)?.control === "free") {
            await Promise.allSettled([
                renamed,
                sessionClient.releaseControl({ sessionId: id }),
            ]);
        }
        await renamed;
    },

    delete: async (id) => {
        await sessionClient.deleteSession({ id });
    },

    setViewing: (id) => {
        const list = sessionWatch?.list.select(id);
        set(({ data }) => ({
            viewingId: id,
            data: list === undefined ? data : mapReady(data, () => list),
        }));
    },
}));

export const useSessions = createLoadedHook(useSessionStore);

export function refreshSessions(): Promise<void> {
    return useSessionStore.getState().refresh();
}

/** Creates a session bound to `directories`, or a scratch directory when empty. */
export function createSession(
    directories: string[],
    settings?: SessionSettings,
): Promise<string> {
    return useSessionStore.getState().create(directories, settings);
}

/**
 * Binds session `id` to `directories` (or scratch when empty); refused during a
 * run.
 */
export function setSessionDirectories(
    id: string,
    directories: string[],
): Promise<void> {
    return useSessionStore.getState().setDirectories(id, directories);
}

export function setViewingSession(id: string | null): void {
    useSessionStore.getState().setViewing(id);
}

export const useWorkspaceStore = create<WorkspaceState>()((set, get) => {
    let mutationEpoch = 0;

    const mutate = (change: (workspaces: Workspace[]) => Workspace[]) => {
        mutationEpoch += 1;
        set(({ data }) => ({ data: mapReady(data, change) }));
    };

    /** Lists again while a creation or a deletion outdates the reply. */
    const listLatest = async (): Promise<Workspace[]> => {
        for (;;) {
            const epochBefore = mutationEpoch;
            // oxlint-disable-next-line no-await-in-loop -- each list replaces the outdated one before it
            const workspaces = await sessionClient.listWorkspaces();
            if (mutationEpoch === epochBefore) {
                return workspaces;
            }
        }
    };

    return {
        data: LOADING,

        refresh: singleFlight(async () => {
            if (get().data.status === "error") {
                set({ data: LOADING });
            }
            try {
                set({ data: ready(await listLatest()) });
            } catch (error) {
                set({ data: loadFailed(error) });
            }
        }),

        create: async (name) => {
            const created = await sessionClient.createWorkspace({ name });
            mutate((workspaces) => withWorkspace(workspaces, created));
            return created;
        },

        delete: async (name) => {
            await sessionClient.deleteWorkspace({ name });
            mutate((workspaces) =>
                workspaces.filter((kept) => kept.name !== name),
            );
        },
    };
});

/**
 * Calls `onEvent` with the listed session `sessionId` and then with each change
 * and the deletion of it, until the returned function is called.
 */
export function followSession(
    sessionId: string,
    onEvent: (event: FollowedSessionEvent) => void,
): () => void {
    const unfollow = addFollower(sessionId, onEvent);
    const session = listedSession(sessionId);
    if (session !== undefined) {
        onEvent({ case: "updated", session });
    }
    return unfollow;
}

/**
 * Lists the directories in `path` on the engine's host, or in its start place
 * without one: the home directory or, on Windows, the home directory and the
 * drives.
 */
export function listDirectories(
    path: string | undefined,
    signal: AbortSignal,
): Promise<ListDirectoriesReply> {
    return sessionClient.listDirectories(
        path === undefined ? {} : { path },
        signal,
    );
}

/**
 * Delivers the frames of the session list until `signal` aborts, reconnecting
 * after every break.
 */
async function watchSessions(
    signal: AbortSignal,
    onFrame: (frame: SessionListFrame) => void,
    onFailure: (error: unknown) => void,
): Promise<void> {
    let failures = 0;
    for (;;) {
        try {
            // oxlint-disable-next-line no-await-in-loop -- the watch consumes one stream before it reconnects
            for await (const frame of sessionClient.watchSessions(signal)) {
                failures = 0;
                onFrame(frame);
            }
        } catch (error) {
            if (!signal.aborted) {
                onFailure(error);
            }
        }
        failures += 1;
        // oxlint-disable-next-line no-await-in-loop -- the watch waits out the backoff before it reconnects
        const waited = await abortableDelay(reconnectDelayMs(failures), signal);
        if (!waited) {
            return;
        }
    }
}

function listedSession(id: string): Session | undefined {
    return readyValue(useSessionStore.getState().data)?.find(
        ({ session }) => session.id === id,
    )?.session;
}
