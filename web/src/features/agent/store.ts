import { create } from "zustand";

import {
    markSessionSeen,
    markSessionTurnFinished,
    setSessionActiveTurn,
} from "@/features/session";
import { InputDelivery, InputDisposition } from "@/gen/lemma/v1/agent_pb";
import { i18n } from "@/i18n";
import { errorText } from "@/i18n/error-text";
import { agentClient, sessionClient } from "@/rpc/clients";

import {
    EMPTY_SESSION_SLICE,
    resolveActivePath,
    resolveSendParent,
} from "./active-path";
import type { TurnStoreSlice } from "./active-path";
import { createActiveTurnRunner } from "./active-turn";
import {
    buildCancelRewindPatch,
    buildMessageLabelPatch,
    buildRewindPatch,
    parseMessageList,
    setDraftEntry,
} from "./session-rewind";
import type { RewindState } from "./session-rewind";

export interface ActiveSessionState extends TurnStoreSlice {
    sessionId: string | null;
    loadedSessionId: string | null;
    rewind: RewindState | null;
    drafts: Record<string, string>;
    setDraft: (sessionKey: string, text: string) => void;
    clearDraft: (sessionKey: string) => void;
    beginCreatedSession: (sessionId: string) => void;
    open: (sessionId: string) => Promise<void>;
    send: (
        providerId: string,
        model: string,
        content: string,
        explicitParentId?: string,
    ) => Promise<void>;
    steer: (
        providerId: string,
        model: string,
        content: string,
    ) => Promise<void>;
    followUp: (
        providerId: string,
        model: string,
        content: string,
    ) => Promise<void>;
    abort: () => Promise<void>;
    switchLeaf: (leafId: string | undefined) => Promise<void>;
    startRewind: (userMessageId: string) => void;
    cancelRewind: () => void;
    labelMessage: (messageId: string, label: string) => Promise<void>;
    reset: () => void;
}

export const useActiveSessionStore = create<ActiveSessionState>()((
    set,
    get,
) => {
    const hydrateSession = async (
        sessionId: string,
        isCurrent?: () => boolean,
    ) => {
        const res = await sessionClient.listMessages({ sessionId });
        if (
            (isCurrent !== undefined && !isCurrent()) ||
            get().sessionId !== sessionId
        ) {
            return null;
        }
        const { treeMessages, leafId, items, activeMessageId } =
            parseMessageList(res);
        if (isCurrent !== undefined) {
            set({ treeMessages, leafId, items });
            return null;
        }
        setSessionActiveTurn(sessionId, activeMessageId);
        if (activeMessageId !== undefined) {
            return { treeMessages, activeMessageId };
        }
        set({
            sessionId,
            loadedSessionId: sessionId,
            treeMessages,
            leafId,
            items,
            rewind: null,
        });
        return null;
    };

    const runner = createActiveTurnRunner({
        patchStore: (p) => set(typeof p === "function" ? (s) => p(s) : p),
        sendInput: ({ parentId, ...req }, signal) =>
            agentClient.sendInput(
                parentId === undefined ? req : { ...req, parentId },
                { signal },
            ),
        watchSession: (sessionId, afterSeq, signal) =>
            agentClient.watchSession({ sessionId, afterSeq }, { signal }),
        abortSession: (sessionId) => agentClient.abortSession({ sessionId }),
        reload: async (sessionId, isCurrent) => {
            await hydrateSession(sessionId, isCurrent);
        },
        failedText: (cause) => errorText(cause, i18n.t),
        onUserMessageStarted: setSessionActiveTurn,
        onTurnOutcome: (sessionId, status) => {
            if (status === "aborted") {
                setSessionActiveTurn(sessionId, undefined);
            } else {
                markSessionTurnFinished(
                    sessionId,
                    status,
                    get().sessionId === sessionId,
                );
            }
        },
    });

    const sendQueued = async (
        delivery: InputDelivery.STEER | InputDelivery.FOLLOW_UP,
        providerId: string,
        model: string,
        content: string,
    ) => {
        const { sessionId } = get();
        if (sessionId === null) {
            return;
        }
        set((s) => ({ drafts: setDraftEntry(s.drafts, sessionId, "") }));
        const res = await agentClient.sendInput({
            sessionId,
            content,
            providerId,
            model,
            delivery,
        });
        if (
            res.disposition === InputDisposition.STARTED &&
            get().sessionId === sessionId &&
            !runner.isWatching(sessionId)
        ) {
            const { treeMessages, leafId } = get();
            await runner.watch({
                sessionId,
                treeMessages,
                activeMessageId: res.messageId,
                fallbackParentId: leafId,
            });
        }
    };

    return {
        sessionId: null,
        loadedSessionId: null,
        drafts: {},
        ...EMPTY_SESSION_SLICE,
        setDraft: (key, text) =>
            set((s) => ({ drafts: setDraftEntry(s.drafts, key, text) })),
        clearDraft: (key) =>
            set((s) => ({ drafts: setDraftEntry(s.drafts, key, "") })),
        beginCreatedSession: (sessionId) => {
            runner.cancel();
            set((s) => ({
                sessionId,
                loadedSessionId: sessionId,
                drafts: setDraftEntry(s.drafts, "", ""),
                ...EMPTY_SESSION_SLICE,
            }));
        },
        open: async (sessionId) => {
            markSessionSeen(sessionId);
            if (get().sessionId === sessionId) {
                set({ loadedSessionId: sessionId });
            } else {
                runner.cancel();
                set({
                    sessionId,
                    loadedSessionId: sessionId,
                    ...EMPTY_SESSION_SLICE,
                });
            }
            const active = await hydrateSession(sessionId);
            if (active !== null && !runner.isWatching(sessionId)) {
                await runner.watch({ sessionId, ...active });
            }
        },
        send: async (providerId, model, content, explicitParentId) => {
            const { sessionId, streaming, rewind, leafId, treeMessages } =
                get();
            if (sessionId === null) {
                return;
            }
            if (streaming) {
                if (explicitParentId === undefined) {
                    await sendQueued(
                        InputDelivery.FOLLOW_UP,
                        providerId,
                        model,
                        content,
                    );
                }
                return;
            }
            const { requestParentId, targetParentId } = resolveSendParent(
                explicitParentId,
                rewind,
                leafId,
            );
            set((s) => ({ drafts: setDraftEntry(s.drafts, sessionId, "") }));
            await runner.send({
                sessionId,
                treeMessages,
                targetParentId,
                requestParentId,
                providerId,
                model,
                content,
            });
        },
        steer: (providerId, model, content) =>
            sendQueued(InputDelivery.STEER, providerId, model, content),
        followUp: (providerId, model, content) =>
            sendQueued(InputDelivery.FOLLOW_UP, providerId, model, content),
        abort: () => runner.abort(),
        switchLeaf: async (leafId) => {
            const { sessionId, streaming } = get();
            if (sessionId === null || streaming) {
                return;
            }
            await sessionClient.setSessionLeaf({
                sessionId,
                ...(leafId === undefined ? {} : { leafId }),
            });
            if (get().sessionId === sessionId) {
                set((s) => ({
                    leafId,
                    items: resolveActivePath(s.treeMessages, leafId),
                    rewind: null,
                }));
            }
        },
        startRewind: (userMessageId) => {
            const patch = buildRewindPatch(get(), userMessageId);
            if (patch !== null) {
                set(patch);
            }
        },
        cancelRewind: () => {
            const patch = buildCancelRewindPatch(get());
            if (patch !== null) {
                set(patch);
            }
        },
        labelMessage: async (messageId, label) => {
            const { sessionId } = get();
            if (sessionId === null) {
                return;
            }
            const res = await sessionClient.setMessageLabel({
                sessionId,
                messageId,
                label,
            });
            if (get().sessionId !== sessionId) {
                return;
            }
            const raw = res.message === undefined ? label : res.message.label;
            set((s) =>
                buildMessageLabelPatch(
                    s.treeMessages,
                    s.leafId,
                    messageId,
                    raw,
                ),
            );
        },
        reset: () => {
            runner.cancel();
            set(useActiveSessionStore.getInitialState(), true);
        },
    };
});

/** Clears any unsent in-memory draft stored for `sessionId`. */
export function clearSessionDraft(sessionId: string): void {
    useActiveSessionStore.getState().clearDraft(sessionId);
}

/** Prepares the store synchronously for a newly created empty session. */
export function beginCreatedSession(sessionId: string): void {
    useActiveSessionStore.getState().beginCreatedSession(sessionId);
}
