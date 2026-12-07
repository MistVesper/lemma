import type { ListMessagesResponse } from "@/gen/lemma/v1/session_pb";

import { nonEmptyId, resolveActivePath } from "./active-path";
import { hydrateToolResults, toUiMessage } from "./ui-message";
import type { UiMessage } from "./ui-message";

/** Pending rewind state while editing/branching from an earlier user question. */
export interface RewindState {
    backupLeafId: string | undefined;
    parentId: string | undefined;
    previousDraft: string;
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
        rewind: RewindState | null;
        leafId: string | undefined;
        drafts: Record<string, string>;
    },
    userMessageId: string,
) {
    const { sessionId, streaming, treeMessages, rewind, leafId, drafts } =
        state;
    if (sessionId === null || streaming) {
        return null;
    }
    const user = treeMessages.find(
        (m) => m.id === userMessageId && m.role === "user",
    );
    if (user === undefined) {
        return null;
    }
    return {
        rewind: {
            backupLeafId: rewind === null ? leafId : rewind.backupLeafId,
            parentId: user.parentId,
            previousDraft:
                rewind === null
                    ? (drafts[sessionId] ?? "")
                    : rewind.previousDraft,
        },
        leafId: user.parentId,
        items: resolveActivePath(treeMessages, user.parentId),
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
    treeMessages: UiMessage[];
    drafts: Record<string, string>;
}) {
    const { sessionId, rewind, treeMessages, drafts } = state;
    if (sessionId === null || rewind === null) {
        return null;
    }
    return {
        leafId: rewind.backupLeafId,
        items: resolveActivePath(treeMessages, rewind.backupLeafId),
        rewind: null,
        drafts: setDraftEntry(drafts, sessionId, rewind.previousDraft),
    };
}

/** Applies a message label update across `treeMessages` and recomputes `items`. */
export function buildMessageLabelPatch(
    treeMessages: UiMessage[],
    leafId: string | undefined,
    messageId: string,
    rawLabel: string | undefined,
) {
    const label = nonEmptyId(rawLabel);
    const updated = treeMessages.map((m) =>
        m.id === messageId ? { ...m, label } : m,
    );
    return { treeMessages: updated, items: resolveActivePath(updated, leafId) };
}

/**
 * Maps a `ListMessagesResponse` into hydrated UI messages, active path items,
 * and normalized pointers.
 */
export function parseMessageList(res: ListMessagesResponse) {
    const treeMessages = hydrateToolResults(res.messages.map(toUiMessage));
    const leafId = nonEmptyId(res.leafId);
    return {
        treeMessages,
        leafId,
        items: resolveActivePath(treeMessages, leafId),
        activeMessageId: nonEmptyId(res.activeMessageId),
    };
}
