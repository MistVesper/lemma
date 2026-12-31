import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { Reply } from "@/gen/wire/Reply";
import type { Request } from "@/gen/wire/Request";
import type { SessionSettings } from "@/gen/wire/SessionSettings";
import { i18n } from "@/i18n";
import { showFailureToast } from "@/store/failure-toast";

import type { ActiveSessionState, FollowSession } from "./active-session-state";
import { firstTurnRequest } from "./first-turn-request";
import {
    EMPTY_SESSION_SETTINGS,
    isEmptySessionSettings,
    sessionSettingsEqual,
} from "./session-request";
import { isSameModel } from "./useModelSelection";

interface NewSessionPorts {
    get: () => ActiveSessionState;
    execute: (request: Request) => Promise<Reply>;
    release: (sessionId: string, request: Request) => Promise<Reply>;
    setDraft: (sessionKey: string, text: string) => void;
    setSessionSettings: (sessionKey: string, settings: SessionSettings) => void;
    clearNewSessionModel: () => void;
    adoptSettings: (sessionId: string, settings: SessionSettings) => void;
    show: (sessionId: string, followSession: FollowSession) => void;
    send: (
        urgency: "submit" | "steer",
        text: string,
        target: TurnTarget,
    ) => void;
}

/**
 * Runs the creation and first-turn handoff of a new session, adopting pinned
 * settings atomically and falling back to an unseen turn if the user navigated
 * away before creation finished.
 */
export async function runNewSession(
    ports: NewSessionPorts,
    input: Parameters<ActiveSessionState["startNewSession"]>[0],
): ReturnType<ActiveSessionState["startNewSession"]> {
    const {
        createSession,
        followSession,
        target,
        settings,
        submittedSettings,
        content,
        signal,
    } = input;
    const {
        openSession: openBefore,
        drafts,
        newSessionModel: submittedModel,
    } = ports.get();
    const submitted = drafts[""] ?? "";
    const sessionId = await createSession(
        isEmptySessionSettings(settings) ? undefined : settings,
    );
    ports.adoptSettings(sessionId, settings);
    const {
        openSession,
        drafts: draftsNow,
        sessionSettings: settingsMapNow,
        newSessionModel: modelNow,
    } = ports.get();
    const homeChanged = (draftsNow[""] ?? "") !== submitted;
    if (!homeChanged) {
        ports.setDraft("", "");
    }
    const homeSettingsNow = settingsMapNow[""] ?? EMPTY_SESSION_SETTINGS;
    if (
        !homeChanged &&
        sessionSettingsEqual(homeSettingsNow, submittedSettings)
    ) {
        ports.setSessionSettings("", EMPTY_SESSION_SETTINGS);
    }
    if (!homeChanged && isSameModel(modelNow, submittedModel)) {
        ports.clearNewSessionModel();
    }
    if (
        signal.aborted ||
        (openSession.case === "open" && openSession !== openBefore)
    ) {
        await askUnseen(ports, sessionId, content, target);
        return { case: "abandoned", sessionId };
    }
    ports.show(sessionId, followSession);
    ports.send("submit", content, target);
    return { case: "opened", sessionId };
}

async function askUnseen(
    ports: NewSessionPorts,
    sessionId: string,
    content: string,
    target: TurnTarget,
): Promise<void> {
    try {
        await ports.execute(firstTurnRequest(sessionId, content, target));
    } catch (error) {
        showFailureToast(error, i18n.t);
        if ((ports.get().drafts[sessionId] ?? "") === "") {
            ports.setDraft(sessionId, content);
        }
    }
    await Promise.allSettled([
        ports.release(sessionId, {
            method: "releaseControl",
            params: { sessionId },
        }),
    ]);
}
