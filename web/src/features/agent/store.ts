import { create } from "zustand";

import type { SurfaceInput } from "@/gen/surface/SurfaceInput";
import type { TreeRow } from "@/gen/surface/TreeRow";
import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { Reply } from "@/gen/wire/Reply";
import type { Request } from "@/gen/wire/Request";
import type { SessionSettings } from "@/gen/wire/SessionSettings";
import { i18n } from "@/i18n";
import { agentClient, sessionClient } from "@/rpc/clients";
import { RpcError } from "@/rpc/errors";
import { showFailureToast } from "@/store/failure-toast";

import type { ActiveSessionState, FollowSession } from "./active-session-state";
import {
    draftSession,
    runControlledSave,
    showDraftSaveFailure,
    withDraft,
} from "./composer-drafts";
import { createDraftSync } from "./draft-sync";
import { runNewSession } from "./new-session-flow";
import { EMPTY_SESSION_SETTINGS, withSessionSettings } from "./session-request";
import { createSessionRequestSync } from "./session-request-sync";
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
        save: (sessionKey, text) =>
            runControlledSave(() =>
                sessionClient.setDraft({ ...draftSession(sessionKey), text }),
            ),
        onSaveFailed: showDraftSaveFailure,
    });
    const requestSync = createSessionRequestSync({
        read: (sessionKey) =>
            sessionClient.getSessionSettings(draftSession(sessionKey)),
        save: (sessionKey, settings) =>
            runControlledSave(() =>
                sessionClient.setSessionSettings({
                    ...draftSession(sessionKey),
                    settings,
                }),
            ),
        onSaveFailed: (error) => showFailureToast(error, i18n.t),
    });
    globalThis.addEventListener("pagehide", draftSync.flush);

    let driver: SurfaceDriver | null = null;
    let unfollow: (() => void) | null = null;

    const showDraft = (key: string, text: string) =>
        set(({ drafts }) => ({ drafts: withDraft(drafts, key, text) }));
    const setDraft = (key: string, text: string) => {
        showDraft(key, text);
        draftSync.edit(key, text);
    };
    const showSettings = (key: string, settings: SessionSettings) =>
        set(({ sessionSettings }) => ({
            sessionSettings: withSessionSettings(
                sessionSettings,
                key,
                settings,
            ),
        }));
    const setSessionSettings = (key: string, settings: SessionSettings) => {
        showSettings(key, settings);
        requestSync.edit(key, settings);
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
        await Promise.all([
            draftSync.settled(sessionId),
            requestSync.settled(sessionId),
        ]);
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
        set({
            openSession: { case: "open", sessionId },
            openSessionPicked: null,
            carriedModel: null,
            ...EMPTY_VIEW,
        });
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
            set({
                openSession: { case: "deleted", sessionId },
                openSessionPicked: null,
                carriedModel: null,
                ...EMPTY_VIEW,
            });
        }
        draftSync.forget(sessionId);
        showDraft(sessionId, "");
        requestSync.forget(sessionId);
        showSettings(sessionId, EMPTY_SESSION_SETTINGS);
    };

    return {
        openSession: { case: "closed" },
        openSessionPicked: null,
        newSessionModel: null,
        carriedModel: null,
        ...EMPTY_VIEW,
        drafts: {},
        sessionSettings: {},
        setOpenSessionPicked: (picked) => set({ openSessionPicked: picked }),
        setNewSessionModel: (choice) =>
            set({ newSessionModel: choice, carriedModel: null }),
        carryModel: (choice) => set({ carriedModel: choice }),
        clearNewSessionModel: () =>
            set({ newSessionModel: null, carriedModel: null }),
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
        setSessionSettings,
        loadSessionSettings: async (sessionKey) => {
            try {
                const loaded = await requestSync.load(sessionKey);
                if (loaded !== null) {
                    showSettings(sessionKey, loaded);
                }
            } catch (error) {
                showFailureToast(error, i18n.t);
            }
        },
        startNewSession: (input) =>
            runNewSession(
                {
                    get,
                    execute: agentClient.execute,
                    release,
                    setDraft,
                    setSessionSettings,
                    clearNewSessionModel: () =>
                        set({ newSessionModel: null, carriedModel: null }),
                    adoptSettings: (sessionId, settings) => {
                        requestSync.adopt(sessionId, settings);
                        showSettings(sessionId, settings);
                    },
                    show,
                    send,
                },
                input,
            ),
        open: (sessionId, followSession) => {
            if (isOpen(sessionId)) {
                if (get().carriedModel !== null) {
                    set({ carriedModel: null });
                }
                return;
            }
            show(sessionId, followSession);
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
            set({
                openSession: { case: "closed" },
                openSessionPicked: null,
                newSessionModel: null,
                carriedModel: null,
                ...EMPTY_VIEW,
            });
        },
        forget,
    };
});

export function forgetSession(sessionId: string): void {
    useActiveSessionStore.getState().forget(sessionId);
}
