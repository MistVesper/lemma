import type { Workspace } from "@/gen/wire/Workspace";
import { createLoadedHook } from "@/store/loaded-hook";

import { useWorkspaceStore } from "./store";
import { forgetDirectory } from "./useSessionDirectories";

export const useWorkspaces = createLoadedHook(useWorkspaceStore);

/**
 * Returns the path to show for a directory. A workspace has none, because its
 * path lies inside the data directory of the engine; while the workspaces are
 * not listed, no directory has one.
 */
export function useShownPath(): (directory: string) => string | undefined {
    const { workspaces, loadState } = useWorkspaces();
    return (directory) =>
        loadState.status === "ready" &&
        workspaces.every(({ path }) => path !== directory)
            ? directory
            : undefined;
}

/** Creates the empty workspace `name`; the engine trims and checks the name. */
export function createWorkspace(name: string): Promise<Workspace> {
    return useWorkspaceStore.getState().create(name);
}

/**
 * Deletes `workspace` with every file in it and drops it from the directories
 * of the new session and the recent ones; the engine refuses it while a session
 * is bound to it.
 */
export async function deleteWorkspace({
    name,
    path,
}: Workspace): Promise<void> {
    await useWorkspaceStore.getState().delete(name);
    forgetDirectory(path);
}
