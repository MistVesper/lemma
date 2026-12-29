import { create } from "zustand";

import type { ListedSession } from "@/gen/surface/ListedSession";
import type { ListDirectoriesReply } from "@/gen/wire/ListDirectoriesReply";
import type { Session } from "@/gen/wire/Session";
import type { SessionListFrame } from "@/gen/wire/SessionListFrame";
import type { Workspace } from "@/gen/wire/Workspace";
import { sessionClient } from "@/rpc/clients";
import { abortableDelay } from "@/store/abortable-delay";
import {
    createLoadedHook,
    LOADING_STATE,
    READY_STATE,
    singleFlight,
} from "@/store/loaded-hook";
import type { LoadState } from "@/store/loaded-hook";
import {
    createSessionList,
    loadSurface,
    reconnectDelayMs,
} from "@/surface/surface";
import type { SessionListHandle } from "@/surface/surface";

export interface SessionState {
    /** The listed sessions, most recently updated first. */
    list: ListedSession[];
    loadState: LoadState;
    viewingId: string | null;
    /**
     * Starts listing the sessions, or starts again after a failure; resolves
     * once they are listed or listing failed. A started list stays up to date.
     */
    refresh: () => Promise<void>;
    create: (directories: string[]) => Promise<string>;
    /** Binds session `id` to `directories` in place of the bound ones. */
    setDirectories: (id: string, directories: string[]) => Promise<void>;
    /** Renames session `id`, which stays free if no client controls it. */
    rename: (id: string, title: string) => Promise<void>;
    delete: (id: string) => Promise<void>;
    setViewing: (id: string | null) => void;
}

export interface WorkspaceState {
    /** The workspaces as last listed, sorted by name regardless of case. */
    workspaces: Workspace[];
    loadState: LoadState;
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

interface SessionFollower {
    sessionId: string;
    onRow: (session: Session) => void;
}

let sessionWatch: SessionWatch | null = null;
const followers = new Set<SessionFollower>();

/** Stops the background `WatchSessions` stream if active. */
export function stopSessionWatch(): void {
    sessionWatch?.stopping.abort();
    sessionWatch?.list.destroy();
    sessionWatch = null;
}

export const useSessionStore = create<SessionState>()((set, get) => ({
    list: [],
    loadState: LOADING_STATE,
    viewingId: null,

    refresh: singleFlight(async () => {
        if (get().loadState.status === "ready") {
            return;
        }
        stopSessionWatch();
        set({ loadState: LOADING_STATE });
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
                set({ list: list.apply(frame), loadState: READY_STATE });
                started.resolve(null);
                deliverRows(frame.sessions);
            },
            (error) => {
                if (get().loadState.status !== "ready") {
                    set({ loadState: { status: "error", error } });
                }
                started.resolve(null);
            },
        );
        await started.promise;
    }),

    create: async (directories) => {
        const session = await sessionClient.createSession({ directories });
        return session.id;
    },

    setDirectories: async (id, directories) => {
        await sessionClient.setSessionDirectories({
            sessionId: id,
            directories,
        });
    },

    rename: async (id, title) => {
        const renamed = sessionClient.renameSession({ id, title });
        if (listedSession(get(), id)?.control === "free") {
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
        set(
            sessionWatch === null
                ? { viewingId: id }
                : { viewingId: id, list: sessionWatch.list.select(id) },
        );
    },
}));

export const useSessions = createLoadedHook(useSessionStore);

export function refreshSessions(): Promise<void> {
    return useSessionStore.getState().refresh();
}

/** Creates a session bound to `directories`, or a scratch directory when empty. */
export function createSession(directories: string[]): Promise<string> {
    return useSessionStore.getState().create(directories);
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

export const useWorkspaceStore = create<WorkspaceState>()((set, get) => ({
    workspaces: [],
    loadState: LOADING_STATE,

    refresh: singleFlight(async () => {
        if (get().loadState.status === "error") {
            set({ loadState: LOADING_STATE });
        }
        try {
            const workspaces = await sessionClient.listWorkspaces();
            set({ workspaces, loadState: READY_STATE });
        } catch (error) {
            set({ loadState: { status: "error", error } });
        }
    }),

    create: async (name) => {
        const created = await sessionClient.createWorkspace({ name });
        set(({ workspaces }) => ({
            workspaces: withWorkspace(workspaces, created),
        }));
        return created;
    },

    delete: async (name) => {
        await sessionClient.deleteWorkspace({ name });
        set(({ workspaces }) => ({
            workspaces: workspaces.filter((kept) => kept.name !== name),
        }));
    },
}));

/**
 * Calls `onRow` with the listed session `sessionId` and then with each new row
 * of it, until the returned function is called.
 */
export function followSession(
    sessionId: string,
    onRow: (session: Session) => void,
): () => void {
    const follower = { sessionId, onRow };
    followers.add(follower);
    const listed = listedSession(useSessionStore.getState(), sessionId);
    if (listed !== undefined) {
        onRow(listed);
    }
    return () => {
        followers.delete(follower);
    };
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

/** `workspaces` with `created` at its place in the engine's order. */
function withWorkspace(
    workspaces: readonly Workspace[],
    created: Workspace,
): Workspace[] {
    const key = created.name.toLowerCase();
    const index = workspaces.findIndex(({ name }) => name.toLowerCase() > key);
    return index === -1
        ? [...workspaces, created]
        : workspaces.toSpliced(index, 0, created);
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

function deliverRows(sessions: readonly Session[]): void {
    for (const session of sessions) {
        for (const { sessionId, onRow } of followers) {
            if (sessionId === session.id) {
                onRow(session);
            }
        }
    }
}

function listedSession(
    { list }: Pick<SessionState, "list">,
    id: string,
): Session | undefined {
    return list.find(({ session }) => session.id === id)?.session;
}
