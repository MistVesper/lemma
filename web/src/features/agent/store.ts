import { create } from "zustand";

import { createSession, markSessionSeen } from "@/features/session";
import type { SurfaceInput } from "@/gen/surface/SurfaceInput";
import type { TreeRow } from "@/gen/surface/TreeRow";
import type { TurnTarget } from "@/gen/surface/TurnTarget";
import { i18n } from "@/i18n";
import { failureText } from "@/i18n/failure-text";
import { agentClient, sessionClient } from "@/rpc/clients";
import { RpcError, toFailure } from "@/rpc/errors";
import { showFailureTextToast, showFailureToast } from "@/store/failure-toast";

import { createDraftSync } from "./draft-sync";
import { adoptDraftRequest, forgetSessionRequest } from "./session-request";
import { EMPTY_VIEW, outputPatch } from "./session-view";
import type { SessionView } from "./session-view";
import { createSurfaceDriver } from "./surface-driver";
import type { SurfaceDriver } from "./surface-driver";

/**
 * The open session and the composer drafts of every session. Actions the
 * session cannot take in its current state change nothing, and their failures
 * show as toasts.
 */
export interface ActiveSessionState extends SessionView {
    sessionId: string | null;
    /** Composer text by session id, `""` for the session not created yet. */
    drafts: Record<string, string>;
    setDraft: (sessionKey: string, text: string) => void;
    loadDraft: (sessionKey: string) => Promise<void>;
    flushDrafts: () => void;
    /** Creates a session, opens it, and asks its first question `content`. */
    startNewSession: (input: {
        directory: string | undefined;
        target: TurnTarget;
        content: string;
    }) => Promise<string>;
    open: (sessionId: string) => void;
    retryLoad: () => void;
    submit: (text: string, target: TurnTarget) => void;
    steer: (text: string, target: TurnTarget) => void;
    regenerate: (questionId: string, target: TurnTarget) => void;
    stop: () => void;
    selectLeaf: (messageId: string) => void;
    rewind: (questionId: string) => void;
    cancelRewind: () => void;
    setLabel: (messageId: string, label: string) => void;
    inspect: (stepId: string | null) => void;
    /** The session tree; the same rows until `status.treeRevision` grows. */
    tree: () => readonly TreeRow[];
    /** Closes the open session, if any; drafts stay. */
    reset: () => void;
}

const NO_ROWS: readonly TreeRow[] = [];

export const useActiveSessionStore = create<ActiveSessionState>()((
    set,
    get,
    api,
) => {
    const draftSync = createDraftSync({
        read: (sessionKey) => sessionClient.getDraft(draftSession(sessionKey)),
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

    let driver: SurfaceDriver | null = null;

    const setDraft = (sessionKey: string, text: string) =>
        set(({ drafts }) => ({ drafts: withDraft(drafts, sessionKey, text) }));

    const restoreDraft = (sessionKey: string, text: string) => {
        if ((get().drafts[sessionKey] ?? "") === "") {
            setDraft(sessionKey, text);
        }
    };

    const apply = (input: SurfaceInput) => driver?.apply(input);

    /** Closes the open session and loads `sessionId` in its place. */
    const show = (sessionId: string) => {
        driver?.close();
        driver = createSurfaceDriver(sessionId, {
            execute: (request, signal) => agentClient.execute(request, signal),
            watchSession: (request, signal) =>
                agentClient.watchSession(request, signal),
            show: (output) => set((state) => outputPatch(state, output)),
            replaceDraft: (text) => setDraft(sessionId, text),
            restoreDraft: (text) => restoreDraft(sessionId, text),
            notify: (failure) =>
                showFailureToast(new RpcError(failure), i18n.t),
        });
        set({ sessionId, ...EMPTY_VIEW });
        apply({ case: "load" });
    };

    /** Sends the composer text, which returns to the composer if it fails. */
    const send = (
        urgency: "submit" | "steer",
        text: string,
        target: TurnTarget,
    ) => {
        const { sessionId } = get();
        if (sessionId !== null) {
            setDraft(sessionId, "");
            apply({ case: urgency, value: { text, target } });
        }
    };

    return {
        sessionId: null,
        ...EMPTY_VIEW,
        drafts: {},
        setDraft,
        loadDraft: async (sessionKey) => {
            try {
                const text = await draftSync.load(sessionKey);
                if (text !== null) {
                    restoreDraft(sessionKey, text);
                }
            } catch (error) {
                showFailureToast(error, i18n.t);
            }
        },
        flushDrafts: draftSync.flush,
        startNewSession: async ({ directory, target, content }) => {
            const sessionId = await createSession(directory);
            adoptDraftRequest(sessionId);
            setDraft("", "");
            show(sessionId);
            send("submit", content, target);
            return sessionId;
        },
        open: (sessionId) => {
            markSessionSeen(sessionId);
            if (get().sessionId !== sessionId) {
                show(sessionId);
            }
        },
        retryLoad: () => apply({ case: "load" }),
        submit: (text, target) => send("submit", text, target),
        steer: (text, target) => send("steer", text, target),
        regenerate: (questionId, target) =>
            apply({ case: "regenerate", value: { questionId, target } }),
        stop: () => apply({ case: "stop" }),
        selectLeaf: (messageId) =>
            apply({ case: "selectLeaf", value: messageId }),
        rewind: (questionId) => {
            const { sessionId, drafts } = get();
            const draft = drafts[sessionId ?? ""] ?? "";
            apply({ case: "rewind", value: { questionId, draft } });
        },
        cancelRewind: () => apply({ case: "cancelRewind" }),
        setLabel: (messageId, label) =>
            apply({ case: "setLabel", value: { messageId, label } }),
        inspect: (stepId) => {
            set({ inspectedStepId: stepId, inspectedDetail: null });
            apply({ case: "inspect", value: stepId });
        },
        tree: () => driver?.tree() ?? NO_ROWS,
        reset: () => {
            driver?.close();
            driver = null;
            set({ sessionId: null, ...EMPTY_VIEW });
        },
    };
});

/** `drafts` with `text` under `key`, or without `key` when `text` is empty. */
function withDraft(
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

function draftSession(sessionKey: string): { sessionId?: string } {
    return sessionKey === "" ? {} : { sessionId: sessionKey };
}

/**
 * Drops what the client keeps for a deleted session: its view when it is open,
 * its unsent draft, and its request choices.
 */
export function forgetSession(sessionId: string): void {
    const store = useActiveSessionStore.getState();
    if (store.sessionId === sessionId) {
        store.reset();
    }
    store.setDraft(sessionId, "");
    forgetSessionRequest(sessionId);
}
