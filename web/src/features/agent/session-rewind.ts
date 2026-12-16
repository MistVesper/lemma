import { MessageRole } from "@/gen/lemma/v1/session_pb";
import type { ListMessagesResponse, Message } from "@/gen/lemma/v1/session_pb";

import type { LiveState } from "./live-state";
import { messageText } from "./message-text";
import { nonEmptyId } from "./send-parent";

/** Pending rewind state while editing/branching from an earlier user question. */
export interface RewindState {
    backupLeafId: string | undefined;
    parentId: string | undefined;
    previousDraft: string;
}

/** Parsed snapshot from `ListMessagesResponse`. */
export interface ParsedMessageSnapshot {
    messages: readonly Message[];
    leafId: string | undefined;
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
        live: LiveState | null;
        messages: readonly Message[];
        rewind: RewindState | null;
        leafId: string | undefined;
        drafts: Record<string, string>;
    },
    userMessageId: string,
) {
    const { sessionId, live, messages, rewind, leafId, drafts } = state;
    if (sessionId === null || live !== null) {
        return null;
    }
    const user = messages.find(
        (m) => m.id === userMessageId && m.role === MessageRole.USER,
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
        drafts: setDraftEntry(drafts, sessionId, messageText(user)),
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
        rewind: null,
        drafts: setDraftEntry(drafts, sessionId, rewind.previousDraft),
    };
}

/** `messages` with `rawLabel` on `messageId`; an empty label clears it. */
export function withMessageLabel(
    messages: readonly Message[],
    messageId: string,
    rawLabel: string | undefined,
): readonly Message[] {
    const label = nonEmptyId(rawLabel);
    return messages.map((m) => (m.id === messageId ? { ...m, label } : m));
}

/** Maps a `ListMessagesResponse` into settled messages and normalized pointers. */
export function parseMessageList(
    res: ListMessagesResponse,
): ParsedMessageSnapshot {
    return {
        messages: res.messages,
        leafId: nonEmptyId(res.leafId),
        activeMessageId: nonEmptyId(res.activeMessageId),
    };
}
