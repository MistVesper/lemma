import type { Workspace } from "@/gen/wire/Workspace";

/**
 * `workspaces` with `created` at its place in the engine's order, or in place
 * of the entry a list reply already brought for the same name.
 */
export function withWorkspace(
    workspaces: readonly Workspace[],
    created: Workspace,
): Workspace[] {
    const key = created.name.toLowerCase();
    const listed = workspaces.findIndex(
        ({ name }) => name.toLowerCase() === key,
    );
    if (listed !== -1) {
        return workspaces.with(listed, created);
    }
    const next = workspaces.findIndex(({ name }) => name.toLowerCase() > key);
    return next === -1
        ? [...workspaces, created]
        : workspaces.toSpliced(next, 0, created);
}
