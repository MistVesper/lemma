import { createLoadedHook } from "@/store/loaded-hook";

import { useSessionStore } from "./store";

export function refreshSessions(): Promise<void> {
    return useSessionStore.getState().refresh();
}

/**
 * Creates an empty session bound to `directories`, or with a generated
 * workspace when there are none, and returns its id.
 */
export function createSession(directories: string[]): Promise<string> {
    return useSessionStore.getState().create(directories);
}

/**
 * Binds session `id` to `directories`, or to its generated workspace when there
 * are none; the engine refuses it during a run.
 */
export function setSessionDirectories(
    id: string,
    directories: string[],
): Promise<void> {
    return useSessionStore.getState().setDirectories(id, directories);
}

export const useSessions = createLoadedHook(useSessionStore);

export function setViewingSession(id: string | null): void {
    useSessionStore.getState().setViewing(id);
}
