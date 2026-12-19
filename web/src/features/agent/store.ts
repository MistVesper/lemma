import { create } from "zustand";

import {
    markSessionTurnFinished,
    setSessionActiveTurn,
} from "@/features/session";
import { InputDelivery } from "@/gen/lemma/v1/agent_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";
import { i18n } from "@/i18n";
import { failureText } from "@/i18n/failure-text";
import { agentClient, sessionClient } from "@/rpc/clients";
import { toFailure } from "@/rpc/errors";
import { showFailureTextToast, showFailureToast } from "@/store/failure-toast";
import { LOADING_STATE } from "@/store/loaded-hook";
import type { LoadState } from "@/store/loaded-hook";

import { createActiveTurnRunner } from "./active-turn";
import { createDraftSync } from "./draft-sync";
import type { LiveState } from "./live-state";
import { resolveSendParent } from "./send-parent";
import {
    EMPTY_SESSION,
    labelActiveMessage,
    openActiveSession,
    restoreDraftIfEmpty,
    sendQueuedInput,
    startNewActiveSession,
    switchActiveLeaf,
} from "./session-actions";
import type { SessionActionPorts } from "./session-actions";
import { forgetSessionRequest } from "./session-request";
import {
    buildCancelRewindPatch,
    buildRewindPatch,
    parseMessageList,
    setDraftEntry,
} from "./session-rewind";
import type { RewindState } from "./session-rewind";
import type { TurnTarget } from "./turn-target";

export interface ActiveSessionState {
    sessionId: string | null;
    loadState: LoadState;
    rewind: RewindState | null;
    drafts: Record<string, string>;
    /** Settled messages of every branch in arrival order. */
    messages: readonly Message[];
    /** End of the active path, which may be a partial message of `live`. */
    leafId: string | undefined;
    /** The watched run, or null between runs. */
    live: LiveState | null;
    setDraft: (sessionKey: string, text: string) => void;
    clearDraft: (sessionKey: string) => void;
    loadDraft: (sessionKey: string) => Promise<void>;
    flushDrafts: () => void;
    startNewSession: (input: {
        directory: string | undefined;
        target: TurnTarget;
        content: string;
    }) => Promise<{ sessionId: string; turn: Promise<void> }>;
    open: (sessionId: string) => Promise<void>;
    send: (
        target: TurnTarget,
        content: string,
        explicitParentId?: string,
    ) => Promise<void>;
    steer: (target: TurnTarget, content: string) => Promise<void>;
    followUp: (target: TurnTarget, content: string) => Promise<void>;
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
    api,
) => {
    let openGen = 0;

    const draftSync = createDraftSync({
        read: async (sessionKey) =>
            (await sessionClient.getDraft(draftSession(sessionKey))).text,
        save: (sessionKey, text) =>
            sessionClient.setDraft({ ...draftSession(sessionKey), text }),
        onSaveFailed: (error) => {
            const failure = toFailure(error);
            if (failure !== undefined) {
                showFailureTextToast(
                    failure,
                    i18n.t("session.draftSaveFailed", {
                        reason: failureText(failure, i18n.t),
                    }),
                    i18n.t,
                );
            }
        },
    });
    api.subscribe((state, previous) => {
        draftSync.follow(previous.drafts, state.drafts);
    });
    globalThis.addEventListener("pagehide", draftSync.flush);

    const runner = createActiveTurnRunner({
        patchStore: (patch) => set(patch),
        sendInput: ({ branch, ...req }, signal) =>
            agentClient.sendInput(
                branch === undefined ? req : { ...req, branch },
                { signal },
            ),
        watchSession: (sessionId, afterSeq, epoch, signal) =>
            agentClient.watchSession(
                { sessionId, afterSeq, epoch },
                { signal },
            ),
        abortSession: (sessionId) => agentClient.abortSession({ sessionId }),
        reloadSnapshot: async (sessionId, isCurrent) => {
            const res = await sessionClient.listMessages({ sessionId });
            if (!isCurrent() || get().sessionId !== sessionId) {
                return null;
            }
            return parseMessageList(res);
        },
        failedText: (failure) => failureText(failure, i18n.t),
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

    const ports: SessionActionPorts = {
        nextGen: () => ++openGen,
        currentGen: () => openGen,
        get,
        set,
        runner,
        listMessages: (sessionId) => sessionClient.listMessages({ sessionId }),
        setSessionLeaf: (sessionId, leafId) =>
            sessionClient.setSessionLeaf({
                sessionId,
                ...(leafId === undefined ? {} : { leafId }),
            }),
        setMessageLabel: (sessionId, messageId, label) =>
            sessionClient.setMessageLabel({ sessionId, messageId, label }),
        sendQueuedRpc: (sessionId, target, content, delivery) =>
            agentClient.sendInput({ ...target, sessionId, content, delivery }),
    };

    return {
        sessionId: null,
        loadState: LOADING_STATE,
        drafts: {},
        ...EMPTY_SESSION,
        setDraft: (key, text) =>
            set((s) => ({ drafts: setDraftEntry(s.drafts, key, text) })),
        clearDraft: (key) =>
            set((s) => ({ drafts: setDraftEntry(s.drafts, key, "") })),
        loadDraft: async (sessionKey) => {
            try {
                const text = await draftSync.load(sessionKey);
                if (text === null || text === "") {
                    return;
                }
                set((s) =>
                    (s.drafts[sessionKey] ?? "") === ""
                        ? { drafts: setDraftEntry(s.drafts, sessionKey, text) }
                        : {},
                );
            } catch (error) {
                showFailureToast(error, i18n.t);
            }
        },
        flushDrafts: draftSync.flush,
        startNewSession: (input) => startNewActiveSession(ports, input),
        open: (sessionId) => openActiveSession(ports, sessionId),
        send: async (target, content, explicitParentId) => {
            const { sessionId, live, rewind, leafId, messages, drafts } = get();
            if (sessionId === null) {
                return;
            }
            if (live !== null) {
                if (explicitParentId === undefined) {
                    await sendQueuedInput(
                        ports,
                        InputDelivery.FOLLOW_UP,
                        target,
                        content,
                    );
                }
                return;
            }
            const { branch, targetParentId } = resolveSendParent(
                explicitParentId,
                rewind,
                leafId,
            );
            const savedDraft =
                explicitParentId === undefined
                    ? (drafts[sessionId] ?? content)
                    : "";
            if (explicitParentId === undefined) {
                set((s) => ({
                    drafts: setDraftEntry(s.drafts, sessionId, ""),
                }));
            }
            await runner.send({
                sessionId,
                messages,
                previousLeafId: leafId,
                previousRewind: rewind,
                targetParentId,
                branch,
                target,
                content,
                onRollback: () =>
                    restoreDraftIfEmpty(set, sessionId, savedDraft),
            });
        },
        steer: (target, content) =>
            sendQueuedInput(ports, InputDelivery.STEER, target, content),
        followUp: (target, content) =>
            sendQueuedInput(ports, InputDelivery.FOLLOW_UP, target, content),
        abort: () => runner.abort(),
        switchLeaf: (leafId) => switchActiveLeaf(ports, leafId),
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
        labelMessage: (messageId, label) =>
            labelActiveMessage(ports, messageId, label),
        reset: () => {
            openGen += 1;
            runner.cancel();
            set(useActiveSessionStore.getInitialState(), true);
        },
    };
});

function draftSession(sessionKey: string): { sessionId?: string } {
    return sessionKey === "" ? {} : { sessionId: sessionKey };
}

/**
 * Drops what the client keeps for a deleted session: its unsent draft and its
 * request choices.
 */
export function forgetSession(sessionId: string): void {
    useActiveSessionStore.getState().clearDraft(sessionId);
    forgetSessionRequest(sessionId);
}
