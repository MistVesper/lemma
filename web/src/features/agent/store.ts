import { create } from "zustand";

import type { SurfaceInput } from "@/gen/surface/SurfaceInput";
import type { TreeRow } from "@/gen/surface/TreeRow";
import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { Reply } from "@/gen/wire/Reply";
import type { Request } from "@/gen/wire/Request";
import { i18n } from "@/i18n";
import { failureText } from "@/i18n/failure-text";
import { agentClient, sessionClient } from "@/rpc/clients";
import { RpcError, toFailure } from "@/rpc/errors";
import { showFailureTextToast, showFailureToast } from "@/store/failure-toast";

import type { ActiveSessionState, FollowSession } from "./active-session-state";
import { createDraftSync } from "./draft-sync";
import { adoptDraftRequest, forgetSessionRequest } from "./session-request";
import { EMPTY_VIEW, outputPatch } from "./session-view";
import { createSurfaceDriver } from "./surface-driver";
import type { SurfaceDriver } from "./surface-driver";

const NO_ROWS: readonly TreeRow[] = [];

export const useActiveSessionStore = create<ActiveSessionState>()((
    set,
    get,
) => {
    const draftSync = createDraftSync({
        read: (sessionKey) => sessionClient.getDraft(draftSession(sessionKey)),
        save: async (sessionKey, text) => {
            try {
                await sessionClient.setDraft({
                    ...draftSession(sessionKey),
                    text,
                });
                return "saved";
            } catch (error) {
                if (isControlledElsewhere(error)) {
                    return "refused";
                }
                throw error;
            }
        },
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
    globalThis.addEventListener("pagehide", draftSync.flush);

    let driver: SurfaceDriver | null = null;
    let unfollow: (() => void) | null = null;

    /** Shows `text` in the composer of `sessionKey` without saving it. */
    const showDraft = (sessionKey: string, text: string) =>
        set(({ drafts }) => ({ drafts: withDraft(drafts, sessionKey, text) }));

    const setDraft = (sessionKey: string, text: string) => {
        showDraft(sessionKey, text);
        draftSync.edit(sessionKey, text);
    };

    const apply = (input: SurfaceInput) => driver?.apply(input);

    const isActive = () => get().status.control === "active";

    /**
     * Frees `sessionId` after its last draft is saved, because a later save
     * would take control again; a session opened again meanwhile keeps it.
     */
    const release = async (
        sessionId: string,
        request: Request,
    ): Promise<Reply> => {
        draftSync.flush();
        await draftSync.settled(sessionId);
        return get().sessionId === sessionId
            ? { case: "releaseControl" }
            : agentClient.execute(request);
    };

    const leave = () => {
        unfollow?.();
        driver?.close();
    };

    /** Closes the open session and loads `sessionId` in its place. */
    const show = (sessionId: string, followSession: FollowSession) => {
        leave();
        driver = createSurfaceDriver(sessionId, {
            execute: (request, signal) =>
                request.method === "releaseControl"
                    ? release(sessionId, request)
                    : agentClient.execute(request, signal),
            watchSession: (request, signal) =>
                agentClient.watchSession(request, signal),
            show: (output) => {
                set((state) => outputPatch(state, output));
                if (!isActive()) {
                    draftSync.cancel(sessionId);
                }
            },
            replaceDraft: (text) => {
                showDraft(sessionId, text);
                if (isActive()) {
                    draftSync.edit(sessionId, text);
                } else {
                    draftSync.adopt(sessionId, text);
                }
            },
            restoreDraft: (text) => {
                if ((get().drafts[sessionId] ?? "") !== "") {
                    return;
                }
                showDraft(sessionId, text);
                if (isActive()) {
                    draftSync.edit(sessionId, text);
                } else {
                    draftSync.cancel(sessionId);
                }
            },
            notify: (failure) =>
                showFailureToast(new RpcError(failure), i18n.t),
        });
        set({ sessionId, ...EMPTY_VIEW });
        apply({ case: "load" });
        unfollow = followSession(sessionId, (session) =>
            apply({ case: "listed", value: session }),
        );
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

    const reset = () => {
        leave();
        unfollow = null;
        driver = null;
        set({ sessionId: null, ...EMPTY_VIEW });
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
                    showDraft(sessionKey, text);
                }
            } catch (error) {
                showFailureToast(error, i18n.t);
            }
        },
        flushDrafts: draftSync.flush,
        startNewSession: async ({
            createSession,
            followSession,
            target,
            content,
        }) => {
            const sessionId = await createSession();
            adoptDraftRequest(sessionId);
            setDraft("", "");
            show(sessionId, followSession);
            send("submit", content, target);
            return sessionId;
        },
        open: (sessionId, followSession) => {
            if (get().sessionId !== sessionId) {
                show(sessionId, followSession);
            }
        },
        retryLoad: () => apply({ case: "load" }),
        submit: (text, target) => send("submit", text, target),
        steer: (text, target) => send("steer", text, target),
        regenerate: (questionId, target) =>
            apply({ case: "regenerate", value: { questionId, target } }),
        stop: () => apply({ case: "stop" }),
        takeControl: () => apply({ case: "takeControl" }),
        selectLeaf: (messageId) =>
            apply({ case: "selectLeaf", value: messageId }),
        rewind: (questionId) => {
            const { sessionId, drafts } = get();
            if (sessionId === null) {
                return;
            }
            const draft = drafts[sessionId] ?? "";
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
        reset,
        forget: (sessionId) => {
            if (get().sessionId === sessionId) {
                reset();
            }
            draftSync.forget(sessionId);
            showDraft(sessionId, "");
            forgetSessionRequest(sessionId);
        },
    };
});

export function forgetSession(sessionId: string): void {
    useActiveSessionStore.getState().forget(sessionId);
}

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

/** Whether the engine refused a change because another client has control. */
function isControlledElsewhere(error: unknown): boolean {
    const failure = toFailure(error);
    return (
        failure?.case === "answered" &&
        failure.value.reason === "session_controlled_elsewhere"
    );
}
