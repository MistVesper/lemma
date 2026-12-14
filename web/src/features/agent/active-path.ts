import { buildTurnSteps } from "./step-details";
import type { TurnStep } from "./step-details";
import type { LiveStep, UiQueuedInput } from "./turn-event-reducer";
import type { UiMessage } from "./ui-message";

/** Branch selector sent on `SendInputRequest.branch`. */
export type SendBranch =
    | { case: "fromRoot"; value: true }
    | { case: "parentMessageId"; value: string }
    | undefined;

/** One user question grouped with its assistant steps along the active path. */
export interface ConversationTurn {
    id: string;
    userMessage: UiMessage;
    finalReply: UiMessage | undefined;
    steps: TurnStep[];
}

/** Store slice fields updated during a live or settled session view. */
export interface TurnStoreSlice {
    treeMessages: UiMessage[];
    leafId: string | undefined;
    settledTurns: ConversationTurn[];
    liveTurn: ConversationTurn | null;
    streaming: boolean;
    turnStartedAtMs: number | null;
    currentStep: LiveStep;
    reconnecting: boolean;
    queuedInputs: UiQueuedInput[];
}

/** Initial state and metadata prepared for a live or resumed turn. */
export interface PreparedTurn {
    providerId: string;
    model: string;
    aiTempId: string;
    userPlaceholderId: string;
    preTree: UiMessage[];
    baseSettledTurns: ConversationTurn[];
    liveItems: UiMessage[];
    patch: TurnStoreSlice;
}

/** Default cleared fields when opening or resetting an active session. */
export const EMPTY_SESSION_SLICE: TurnStoreSlice & { rewind: null } = {
    treeMessages: [],
    leafId: undefined,
    settledTurns: [],
    liveTurn: null,
    streaming: false,
    turnStartedAtMs: null,
    currentStep: null,
    reconnecting: false,
    queuedInputs: [],
    rewind: null,
};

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

/**
 * Resolves the active branch path from root to `effectiveLeafId` in
 * oldest-first order.
 */
export function resolveActivePath(
    allMessages: readonly UiMessage[],
    effectiveLeafId: string | undefined,
): UiMessage[] {
    if (effectiveLeafId === undefined) {
        return [];
    }
    const byId = new Map(allMessages.map((item) => [item.id, item]));
    const visited = new Set<string>();
    const reversed: UiMessage[] = [];
    let cursor: string | undefined = effectiveLeafId;
    while (cursor !== undefined && !visited.has(cursor)) {
        const current = byId.get(cursor);
        if (current === undefined) {
            break;
        }
        visited.add(cursor);
        reversed.push(current);
        cursor = current.parentId;
    }
    return reversed.toReversed();
}

/** Groups an active path into conversation turns. */
export function groupTurns(
    activePath: readonly UiMessage[],
): ConversationTurn[] {
    const turns: ConversationTurn[] = [];
    let currentUser: UiMessage | null = null;
    let currentItems: UiMessage[] = [];
    const flush = () => {
        if (currentUser === null) {
            return;
        }
        const assistantSteps = currentItems.filter(
            (item) => item.role === "assistant",
        );
        turns.push({
            id: currentUser.id,
            userMessage: currentUser,
            finalReply: assistantSteps.at(-1),
            steps: buildTurnSteps(assistantSteps),
        });
    };
    for (const item of activePath) {
        if (item.role === "user") {
            flush();
            currentUser = item;
            currentItems = [];
        } else if (currentUser !== null) {
            currentItems.push(item);
        }
    }
    flush();
    return turns;
}

/**
 * Extracts the active live `ConversationTurn` from `items`, or `null` when
 * empty.
 */
export function toLiveTurn(
    items: readonly UiMessage[],
): ConversationTurn | null {
    return groupTurns(items)[0] ?? null;
}

/** Prepares initial optimistic state for a new outgoing user turn. */
export function prepareNewTurn(
    treeMessages: UiMessage[],
    targetParentId: string | undefined,
    baseSettledTurns: ConversationTurn[],
    providerId: string,
    model: string,
    content: string,
): PreparedTurn {
    const now = Date.now();
    const userEntry = makeUser(
        crypto.randomUUID(),
        targetParentId,
        content,
        now,
    );
    return buildPreparedTurn(
        treeMessages,
        baseSettledTurns,
        userEntry,
        providerId,
        model,
        now,
    );
}

/** Prepares initial live-turn state when watching an active session run. */
export function prepareResumedTurn(
    treeMessages: UiMessage[],
    activeMessageId: string,
    fallbackParentId?: string,
): PreparedTurn {
    const activeUser = treeMessages.find((m) => m.id === activeMessageId);
    const firstReply = treeMessages.find(
        (m) => m.parentId === activeMessageId && m.role === "assistant",
    );
    const preTree = removeSubtree(treeMessages, activeMessageId);
    const parentId =
        activeUser === undefined ? fallbackParentId : activeUser.parentId;
    const baseSettledTurns = groupTurns(resolveActivePath(preTree, parentId));
    return buildPreparedTurn(
        preTree,
        baseSettledTurns,
        activeUser ?? makeUser(activeMessageId, parentId, ""),
        firstReply?.providerId ?? "",
        firstReply?.model ?? "",
        activeUser?.createdAtMs ?? Date.now(),
    );
}

function buildPreparedTurn(
    preTree: UiMessage[],
    baseSettledTurns: ConversationTurn[],
    userEntry: UiMessage,
    providerId: string,
    model: string,
    turnStartedAtMs: number,
): PreparedTurn {
    const aiTempId = `${userEntry.id}:ai`;
    const aiEntry: UiMessage = {
        id: aiTempId,
        parentId: userEntry.id,
        role: "assistant",
        blocks: [],
        content: "",
        thinking: "",
        status: "streaming",
        providerId,
        model,
        toolCalls: [],
        createdAtMs: userEntry.createdAtMs,
    };
    const liveItems = [userEntry, aiEntry];
    return {
        providerId,
        model,
        aiTempId,
        userPlaceholderId: userEntry.id,
        preTree,
        baseSettledTurns,
        liveItems,
        patch: {
            treeMessages: [...preTree, ...liveItems],
            leafId: aiTempId,
            settledTurns: baseSettledTurns,
            liveTurn: {
                id: userEntry.id,
                userMessage: userEntry,
                finalReply: aiEntry,
                steps: [],
            },
            streaming: true,
            turnStartedAtMs,
            currentStep: null,
            reconnecting: false,
            queuedInputs: [],
        },
    };
}

function makeUser(
    id: string,
    parentId: string | undefined,
    content: string,
    createdAtMs?: number,
): UiMessage {
    return {
        id,
        parentId,
        role: "user",
        blocks: [{ kind: "text", text: content }],
        content,
        thinking: "",
        status: "done",
        providerId: "",
        model: "",
        toolCalls: [],
        createdAtMs,
    };
}

function removeSubtree(items: UiMessage[], rootId: string): UiMessage[] {
    const removed = new Set<string>([rootId]);
    let prevSize = 0;
    while (removed.size > prevSize) {
        prevSize = removed.size;
        for (const it of items) {
            if (it.parentId !== undefined && removed.has(it.parentId)) {
                removed.add(it.id);
            }
        }
    }
    return items.filter((item) => !removed.has(item.id));
}
