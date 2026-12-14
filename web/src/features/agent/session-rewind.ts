import type { ListMessagesResponse } from "@/gen/lemma/v1/session_pb";

import { groupTurns, nonEmptyId, resolveActivePath } from "./active-path";
import type { ConversationTurn } from "./active-path";
import { hydrateToolResults, toUiMessage } from "./ui-message";
import type { UiMessage } from "./ui-message";

/** Pending rewind state while editing/branching from an earlier user question. */
export interface RewindState {
    backupLeafId: string | undefined;
    backupSettledTurns: ConversationTurn[];
    parentId: string | undefined;
    previousDraft: string;
}

/** Parsed snapshot from `ListMessagesResponse`. */
export interface ParsedMessageSnapshot {
    treeMessages: UiMessage[];
    leafId: string | undefined;
    settledTurns: ConversationTurn[];
    activeMessageId: string | undefined;
}

/** Inserts a non-empty draft for `key` or deletes `key` when `text` is empty. */
export function setDraftEntry(
    drafts: Record<string, string>,
    key: string,
    text: string,
): Record<string, string> {
    if (text !== "") {
        return { ...drafts, [key]: text };
    }
    const { [key]: _removed, ...rest } = drafts;
    return key in drafts ? rest : drafts;
}

/**
 * Computes the rewound store patch for editing `userMessageId`, or null when
 * ineligible.
 */
export function buildRewindPatch(
    state: {
        sessionId: string | null;
        streaming: boolean;
        treeMessages: UiMessage[];
        settledTurns: ConversationTurn[];
        rewind: RewindState | null;
        leafId: string | undefined;
        drafts: Record<string, string>;
    },
    userMessageId: string,
) {
    const {
        sessionId,
        streaming,
        treeMessages,
        settledTurns,
        rewind,
        leafId,
        drafts,
    } = state;
    if (sessionId === null || streaming) {
        return null;
    }
    const user = treeMessages.find(
        (m) => m.id === userMessageId && m.role === "user",
    );
    if (user === undefined) {
        return null;
    }
    const backupSettledTurns =
        rewind === null ? settledTurns : rewind.backupSettledTurns;
    const cutIdx = backupSettledTurns.findIndex((t) => t.id === userMessageId);
    const rewoundTurns =
        cutIdx >= 0
            ? backupSettledTurns.slice(0, cutIdx)
            : groupTurns(resolveActivePath(treeMessages, user.parentId));
    return {
        rewind: {
            backupLeafId: rewind === null ? leafId : rewind.backupLeafId,
            backupSettledTurns,
            parentId: user.parentId,
            previousDraft:
                rewind === null
                    ? (drafts[sessionId] ?? "")
                    : rewind.previousDraft,
        },
        leafId: user.parentId,
        settledTurns: rewoundTurns,
        drafts: setDraftEntry(drafts, sessionId, user.content),
    };
}

/**
 * Computes the restored store patch when canceling an active rewind, or null
 * when inactive.
 */
export function buildCancelRewindPatch(state: {
    sessionId: string | null;
    rewind: RewindState | null;
    drafts: Record<string, string>;
}) {
    const { sessionId, rewind, drafts } = state;
    if (sessionId === null || rewind === null) {
        return null;
    }
    return {
        leafId: rewind.backupLeafId,
        settledTurns: rewind.backupSettledTurns,
        rewind: null,
        drafts: setDraftEntry(drafts, sessionId, rewind.previousDraft),
    };
}

/**
 * Applies a message label update across `treeMessages`, preserving `===`
 * references on unaffected `ConversationTurn` entries in `settledTurns`.
 */
export function buildMessageLabelPatch(
    treeMessages: UiMessage[],
    settledTurns: ConversationTurn[],
    messageId: string,
    rawLabel: string | undefined,
) {
    const label = nonEmptyId(rawLabel);
    const updatedTree = treeMessages.map((m) =>
        m.id === messageId ? { ...m, label } : m,
    );
    const updatedTurns = settledTurns.map((turn) => {
        if (turn.userMessage.id === messageId) {
            return { ...turn, userMessage: { ...turn.userMessage, label } };
        }
        if (turn.finalReply?.id === messageId) {
            return { ...turn, finalReply: { ...turn.finalReply, label } };
        }
        return turn;
    });
    return { treeMessages: updatedTree, settledTurns: updatedTurns };
}

/**
 * Maps a `ListMessagesResponse` into hydrated UI messages, settled turns, and
 * normalized pointers.
 */
export function parseMessageList(
    res: ListMessagesResponse,
): ParsedMessageSnapshot {
    const treeMessages = hydrateToolResults(res.messages.map(toUiMessage));
    const leafId = nonEmptyId(res.leafId);
    return {
        treeMessages,
        leafId,
        settledTurns: groupTurns(resolveActivePath(treeMessages, leafId)),
        activeMessageId: nonEmptyId(res.activeMessageId),
    };
}
