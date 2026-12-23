import type { BranchTarget } from "@/gen/wire/BranchTarget";

/**
 * Resolves the `SendInputRequest.branch` target and local parent ID for a new
 * turn; an explicit parent, whose empty ID stands for the root, wins over a
 * pending rewind, which wins over the active leaf.
 */
export function resolveSendParent(
    explicitParentId: string | undefined,
    rewind: { parentId: string | undefined } | null,
    leafId: string | undefined,
): { branch: BranchTarget; targetParentId: string | undefined } {
    if (explicitParentId !== undefined) {
        return toParentTarget(
            explicitParentId === "" ? undefined : explicitParentId,
        );
    }
    if (rewind !== null) {
        return toParentTarget(rewind.parentId);
    }
    return { branch: { case: "activeLeaf" }, targetParentId: leafId };
}

function toParentTarget(parent: string | undefined): {
    branch: BranchTarget;
    targetParentId: string | undefined;
} {
    return {
        branch:
            parent === undefined
                ? { case: "root" }
                : { case: "message", value: parent },
        targetParentId: parent,
    };
}
