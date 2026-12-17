import { MessageRole, MessageStatus } from "@/gen/lemma/v1/session_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";

import { NO_SEARCHES } from "./live-state";
import type { LiveState } from "./live-state";
import { buildTurnSteps } from "./step-details";
import type { TurnStep } from "./step-details";

/** One user question with its assistant steps along the active path. */
export interface ConversationTurn {
    id: string;
    userMessage: Message;
    finalReply: Message | undefined;
    steps: readonly TurnStep[];
    /** The turn still runs, so its reply may grow and its steps may run. */
    open: boolean;
}

/** The turns along the active path, split at the turn that still runs. */
export interface Conversation {
    settledTurns: readonly ConversationTurn[];
    liveTurn: ConversationTurn | null;
}

export type ReplyState = "streaming" | "done" | "aborted" | "error";

interface ConversationSource {
    messages: readonly Message[];
    leafId: string | undefined;
    live: LiveState | null;
}

interface TurnSegment {
    user: Message;
    items: Message[];
}

const indexes = new WeakMap<readonly Message[], ReadonlyMap<string, Message>>();
const closedTurns = new WeakMap<
    Message,
    { items: readonly Message[]; turn: ConversationTurn }
>();
let latest: { source: ConversationSource; conversation: Conversation } | null =
    null;

/**
 * The conversation along the active path. The result is remembered for the
 * latest `messages`, `leafId`, and `live`, and each closed turn keeps its
 * object while its messages stay the same, so streamed frames rebuild only the
 * live turn.
 */
export function selectConversation(source: ConversationSource): Conversation {
    if (
        latest !== null &&
        latest.source.messages === source.messages &&
        latest.source.leafId === source.leafId &&
        latest.source.live === source.live
    ) {
        return latest.conversation;
    }
    const { messages, leafId, live } = source;
    const segments = splitTurns(
        resolveActivePath(messages, live?.unsettled ?? [], leafId),
    );
    const openSegment = live?.turnOpen === true ? segments.pop() : undefined;
    const settledTurns = segments.map(closedTurn);
    const previous = latest?.conversation.settledTurns;
    const conversation: Conversation = {
        settledTurns:
            previous !== undefined && sameElements(previous, settledTurns)
                ? previous
                : settledTurns,
        liveTurn:
            live === null || openSegment === undefined
                ? null
                : buildTurn(openSegment, true, live.searching),
    };
    latest = { source: { messages, leafId, live }, conversation };
    return conversation;
}

/**
 * The messages from the root to `leafId` in oldest-first order, looking each
 * one up among `unsettled` before `messages`.
 */
export function resolveActivePath(
    messages: readonly Message[],
    unsettled: readonly Message[],
    leafId: string | undefined,
): Message[] {
    const byId = messageIndex(messages);
    const path: Message[] = [];
    for (
        let message = findMessage(byId, unsettled, leafId);
        message !== undefined;
        message = findMessage(byId, unsettled, message.parentId)
    ) {
        path.push(message);
    }
    return path.toReversed();
}

/**
 * The settled message nearest `leafId` along its path, which the session tree
 * marks as the active leaf while the run's partial messages stay off the tree.
 */
export function settledLeafId(
    leafId: string | undefined,
    unsettled: readonly Message[],
): string | undefined {
    const partial = unsettled.find((m) => m.id === leafId);
    return partial === undefined
        ? leafId
        : settledLeafId(partial.parentId, unsettled);
}

/** How `turn` shows its final reply. */
export function replyState(turn: ConversationTurn): ReplyState | undefined {
    if (turn.open) {
        return "streaming";
    }
    switch (turn.finalReply?.status) {
        case undefined:
            return undefined;
        case MessageStatus.ABORTED:
            return "aborted";
        case MessageStatus.ERROR:
            return "error";
        default:
            return "done";
    }
}

function messageIndex(
    messages: readonly Message[],
): ReadonlyMap<string, Message> {
    const cached = indexes.get(messages);
    if (cached !== undefined) {
        return cached;
    }
    const byId = new Map(messages.map((m) => [m.id, m]));
    indexes.set(messages, byId);
    return byId;
}

function findMessage(
    byId: ReadonlyMap<string, Message>,
    unsettled: readonly Message[],
    id: string | undefined,
): Message | undefined {
    if (id === undefined) {
        return undefined;
    }
    return unsettled.find((m) => m.id === id) ?? byId.get(id);
}

function splitTurns(path: readonly Message[]): TurnSegment[] {
    const segments: TurnSegment[] = [];
    for (const message of path) {
        if (message.role === MessageRole.USER) {
            segments.push({ user: message, items: [] });
        } else {
            segments.at(-1)?.items.push(message);
        }
    }
    return segments;
}

function closedTurn(segment: TurnSegment): ConversationTurn {
    const cached = closedTurns.get(segment.user);
    if (cached !== undefined && sameElements(cached.items, segment.items)) {
        return cached.turn;
    }
    const turn = buildTurn(segment, false, NO_SEARCHES);
    closedTurns.set(segment.user, { items: segment.items, turn });
    return turn;
}

function buildTurn(
    segment: TurnSegment,
    open: boolean,
    searching: ReadonlySet<string>,
): ConversationTurn {
    return {
        id: segment.user.id,
        userMessage: segment.user,
        finalReply: segment.items.findLast(
            (m) => m.role === MessageRole.ASSISTANT,
        ),
        steps: buildTurnSteps(segment.items, open, searching),
        open,
    };
}

function sameElements<T>(a: readonly T[], b: readonly T[]): boolean {
    return a.length === b.length && a.every((item, index) => item === b[index]);
}
