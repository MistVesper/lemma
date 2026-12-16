import { groupTurns, resolveActivePath } from "./active-path";
import type { ConversationTurn, TurnStoreSlice } from "./active-path";
import type { UiMessage } from "./ui-message";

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
