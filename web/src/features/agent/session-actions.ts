import {
    createSession,
    markSessionSeen,
    setSessionActiveTurn,
} from "@/features/session";
import type { ListMessagesReply } from "@/gen/wire/ListMessagesReply";
import type { Message } from "@/gen/wire/Message";
import type { QueueDelivery } from "@/gen/wire/QueueDelivery";
import type { SendInputReply } from "@/gen/wire/SendInputReply";
import { LOADING_STATE, READY_STATE } from "@/store/loaded-hook";

import type { createActiveTurnRunner } from "./active-turn";
import { adoptDraftRequest } from "./session-request";
import { setDraftEntry, withMessageLabel } from "./session-rewind";
import type { ActiveSessionState } from "./store";
import type { TurnTarget } from "./turn-target";

/** The session fields cleared when the stage opens or starts a session. */
export const EMPTY_SESSION: Pick<
    ActiveSessionState,
    "messages" | "leafId" | "live" | "rewind"
> = { messages: [], leafId: undefined, live: null, rewind: null };

type StoreSet = (
    partial:
        | Partial<ActiveSessionState>
        | ((state: ActiveSessionState) => Partial<ActiveSessionState>),
) => void;

type Runner = ReturnType<typeof createActiveTurnRunner>;

export interface SessionActionPorts {
    nextGen: () => number;
    currentGen: () => number;
    get: () => ActiveSessionState;
    set: StoreSet;
    runner: Runner;
    listMessages: (sessionId: string) => Promise<ListMessagesReply>;
    setSessionLeaf: (
        sessionId: string,
        leafId: string | undefined,
    ) => Promise<unknown>;
    setMessageLabel: (
        sessionId: string,
        messageId: string,
        label: string,
    ) => Promise<Message>;
    sendQueuedRpc: (
        sessionId: string,
        target: TurnTarget,
        content: string,
        delivery: QueueDelivery,
    ) => Promise<SendInputReply>;
}

/**
 * Restores `savedDraft` under `sessionId` if the user has not typed a new
 * draft.
 */
export function restoreDraftIfEmpty(
    set: StoreSet,
    sessionId: string,
    savedDraft: string,
): void {
    if (savedDraft === "") {
        return;
    }
    set((s) =>
        (s.drafts[sessionId] ?? "") === ""
            ? { drafts: setDraftEntry(s.drafts, sessionId, savedDraft) }
            : {},
    );
}

/**
 * Atomically creates a session, adopts the home draft request, clears the home
 * draft, and starts the first turn, which restores `content` as the session's
 * draft when it fails.
 */
export async function startNewActiveSession(
    ports: SessionActionPorts,
    input: {
        directory: string | undefined;
        target: TurnTarget;
        content: string;
    },
): Promise<{ sessionId: string; turn: Promise<void> }> {
    const sessionId = await createSession(input.directory);
    adoptDraftRequest(sessionId);
    ports.nextGen();
    ports.runner.cancel();
    ports.set((s) => ({
        sessionId,
        loadState: READY_STATE,
        drafts: setDraftEntry(s.drafts, "", ""),
        ...EMPTY_SESSION,
    }));
    const turn = ports.get().send(input.target, input.content);
    return { sessionId, turn };
}

/**
 * Loads `sessionId` with generation-guarded `listMessages` hydration, resuming
 * live watch when `activeMessageId` is present or surfacing `loadState:
 * error`.
 */
export async function openActiveSession(
    ports: SessionActionPorts,
    sessionId: string,
): Promise<void> {
    markSessionSeen(sessionId);
    const current = ports.get();
    if (
        current.sessionId === sessionId &&
        current.loadState.status === "ready" &&
        ports.runner.isWatching(sessionId)
    ) {
        return;
    }
    const gen = ports.nextGen();
    ports.runner.cancel();
    if (current.sessionId === sessionId) {
        ports.set({ loadState: LOADING_STATE });
    } else {
        ports.set({ sessionId, loadState: LOADING_STATE, ...EMPTY_SESSION });
    }
    try {
        const { messages, leafId, activeMessageId } =
            await ports.listMessages(sessionId);
        if (gen !== ports.currentGen() || ports.get().sessionId !== sessionId) {
            return;
        }
        setSessionActiveTurn(sessionId, activeMessageId);
        if (activeMessageId !== undefined) {
            ports.set({ loadState: READY_STATE });
            await ports.runner.watch({ sessionId, messages, leafId });
            return;
        }
        ports.set({
            sessionId,
            loadState: READY_STATE,
            messages,
            leafId,
            live: null,
            rewind: null,
        });
    } catch (error) {
        if (gen !== ports.currentGen() || ports.get().sessionId !== sessionId) {
            return;
        }
        ports.set({ loadState: { status: "error", error } });
    }
}

/**
 * Dispatches a `steer` or `followUp` input, preserving the composer draft on
 * failure and attaching a live watcher if the server started a new run.
 */
export async function sendQueuedInput(
    ports: SessionActionPorts,
    delivery: QueueDelivery,
    target: TurnTarget,
    content: string,
): Promise<void> {
    const { sessionId, drafts } = ports.get();
    if (sessionId === null) {
        return;
    }
    const savedDraft = drafts[sessionId] ?? content;
    ports.set((s) => ({ drafts: setDraftEntry(s.drafts, sessionId, "") }));
    try {
        const res = await ports.sendQueuedRpc(
            sessionId,
            target,
            content,
            delivery,
        );
        if (
            res.disposition === "started" &&
            ports.get().sessionId === sessionId &&
            !ports.runner.isWatching(sessionId)
        ) {
            const { messages, leafId } = ports.get();
            await ports.runner.watch({ sessionId, messages, leafId });
        }
    } catch (error) {
        restoreDraftIfEmpty(ports.set, sessionId, savedDraft);
        throw error;
    }
}

/** Switches the persisted active leaf of the current session between runs. */
export async function switchActiveLeaf(
    ports: SessionActionPorts,
    leafId: string | undefined,
): Promise<void> {
    const { sessionId, live } = ports.get();
    if (sessionId === null || live !== null) {
        return;
    }
    await ports.setSessionLeaf(sessionId, leafId);
    if (ports.get().sessionId === sessionId) {
        ports.set({ leafId, rewind: null });
    }
}

/** Saves `label` on `messageId` and patches it in `messages`. */
export async function labelActiveMessage(
    ports: SessionActionPorts,
    messageId: string,
    label: string,
): Promise<void> {
    const { sessionId } = ports.get();
    if (sessionId === null) {
        return;
    }
    const labelled = await ports.setMessageLabel(sessionId, messageId, label);
    if (ports.get().sessionId !== sessionId) {
        return;
    }
    ports.set((s) => ({
        messages: withMessageLabel(s.messages, messageId, labelled.label),
    }));
}
