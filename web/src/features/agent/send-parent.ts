/** Branch selector sent on `SendInputRequest.branch`. */
export type SendBranch =
    | { case: "fromRoot"; value: true }
    | { case: "parentMessageId"; value: string }
    | undefined;

/** Normalizes empty or absent protocol identifier strings to undefined. */
export function nonEmptyId(value: string | undefined): string | undefined {
    return value === undefined || value === "" ? undefined : value;
}

/**
 * Resolves the `SendInputRequest.branch` selector and local parent ID for a new
 * turn; an explicit parent wins over a pending rewind, which wins over the
 * active leaf.
 */
export function resolveSendParent(
    explicitParentId: string | undefined,
    rewind: { parentId: string | undefined } | null,
    leafId: string | undefined,
): { branch: SendBranch; targetParentId: string | undefined } {
    if (explicitParentId !== undefined) {
        return toParentTarget(nonEmptyId(explicitParentId));
    }
    if (rewind !== null) {
        return toParentTarget(rewind.parentId);
    }
    return { branch: undefined, targetParentId: leafId };
}

function toParentTarget(parent: string | undefined): {
    branch: SendBranch;
    targetParentId: string | undefined;
} {
    return {
        branch:
            parent === undefined
                ? { case: "fromRoot", value: true }
                : { case: "parentMessageId", value: parent },
        targetParentId: parent,
    };
}
