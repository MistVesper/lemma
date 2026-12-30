import { create } from "zustand";

import type { SurfaceInput } from "@/gen/surface/SurfaceInput";
import type { TreeRow } from "@/gen/surface/TreeRow";
import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { Reply } from "@/gen/wire/Reply";
import type { Request } from "@/gen/wire/Request";
import { i18n } from "@/i18n";
import { agentClient, sessionClient } from "@/rpc/clients";
import { RpcError } from "@/rpc/errors";
import { showFailureToast } from "@/store/failure-toast";

import type { ActiveSessionState, FollowSession } from "./active-session-state";
import {
    draftSession,
    isControlledElsewhere,
    showDraftSaveFailure,
    withDraft,
} from "./composer-drafts";
import { createDraftSync } from "./draft-sync";
import { firstTurnRequest } from "./first-turn-request";
import { forgetSessionRequest, takeDraftRequest } from "./session-request";
import { EMPTY_VIEW, inspectedStepId, outputPatch } from "./session-view";
import type { PaneSelection } from "./session-view";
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
        onSaveFailed: showDraftSaveFailure,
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

    const isOpen = (sessionId: string) => {
        const { openSession } = get();
        return (
            openSession.case === "open" && openSession.sessionId === sessionId
        );
    };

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
        return isOpen(sessionId)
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
        set({ openSession: { case: "open", sessionId }, ...EMPTY_VIEW });
        apply({ case: "load" });
        unfollow = followSession(sessionId, (event) => {
            switch (event.case) {
                case "updated":
                    apply({ case: "listed", value: event.session });
                    break;
                case "deleted":
                    forget(sessionId);
                    break;
            }
        });
    };

    /** Sends the composer text, which returns to the composer if it fails. */
    const send = (
        urgency: "submit" | "steer",
        text: string,
        target: TurnTarget,
    ) => {
        const { openSession } = get();
        if (openSession.case === "open") {
            setDraft(openSession.sessionId, "");
            apply({ case: urgency, value: { text, target } });
        }
    };

    /**
     * Runs the first turn of session `sessionId` without opening it. A question
     * that fails becomes the draft of the session.
     */
    const askUnseen = async (
        sessionId: string,
        content: string,
        target: TurnTarget,
    ) => {
        try {
            await agentClient.execute(
                firstTurnRequest(sessionId, content, target),
            );
        } catch (error) {
            showFailureToast(error, i18n.t);
            if ((get().drafts[sessionId] ?? "") === "") {
                setDraft(sessionId, content);
            }
        }
        await Promise.allSettled([
            release(sessionId, {
                method: "releaseControl",
                params: { sessionId },
            }),
        ]);
    };

    const showPane = (rightPane: PaneSelection | null) => {
        const stepId = inspectedStepId(rightPane);
        if (stepId === inspectedStepId(get().rightPane)) {
            set({ rightPane });
            return;
        }
        set({ rightPane, inspectedDetail: null });
        apply({ case: "inspect", value: stepId });
    };

    const forget = (sessionId: string) => {
        if (isOpen(sessionId)) {
            unfollow?.();
            driver?.discard();
            unfollow = null;
            driver = null;
            set({ openSession: { case: "deleted", sessionId }, ...EMPTY_VIEW });
        }
        draftSync.forget(sessionId);
        showDraft(sessionId, "");
        forgetSessionRequest(sessionId);
    };

    return {
        openSession: { case: "closed" },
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
            signal,
        }) => {
            const { openSession: openBefore, drafts } = get();
            const submitted = drafts[""] ?? "";
            const adoptRequest = takeDraftRequest();
            const sessionId = await createSession();
            const { openSession, drafts: draftsNow } = get();
            const homeChanged = (draftsNow[""] ?? "") !== submitted;
            if (!homeChanged) {
                setDraft("", "");
            }
            adoptRequest(sessionId, homeChanged);
            if (
                signal.aborted ||
                (openSession.case === "open" && openSession !== openBefore)
            ) {
                await askUnseen(sessionId, content, target);
                return { case: "abandoned", sessionId };
            }
            show(sessionId, followSession);
            send("submit", content, target);
            return { case: "opened", sessionId };
        },
        open: (sessionId, followSession) => {
            if (!isOpen(sessionId)) {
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
            const { openSession, drafts } = get();
            if (openSession.case !== "open") {
                return;
            }
            const draft = drafts[openSession.sessionId] ?? "";
            apply({ case: "rewind", value: { questionId, draft } });
        },
        cancelRewind: () => apply({ case: "cancelRewind" }),
        setLabel: (messageId, label) =>
            apply({ case: "setLabel", value: { messageId, label } }),
        openStep: (stepId) => showPane({ mode: "step", stepId }),
        openCode: (code, language) =>
            showPane({ mode: "code", code, language }),
        togglePane: (mode) =>
            showPane(get().rightPane?.mode === mode ? null : { mode }),
        closePane: () => showPane(null),
        tree: () => driver?.tree() ?? NO_ROWS,
        reset: () => {
            leave();
            unfollow = null;
            driver = null;
            set({ openSession: { case: "closed" }, ...EMPTY_VIEW });
        },
        forget,
    };
});

export function forgetSession(sessionId: string): void {
    useActiveSessionStore.getState().forget(sessionId);
}
