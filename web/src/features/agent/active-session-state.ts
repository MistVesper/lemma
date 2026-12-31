import type { TreeRow } from "@/gen/surface/TreeRow";
import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { SessionSettings } from "@/gen/wire/SessionSettings";
import type { FollowedSessionEvent } from "@/store/followed-session-event";

import type { SessionView } from "./session-view";
import type { PickedModel } from "./useModelSelection";

/**
 * Subscribes to what the session list reports of `sessionId` and returns an
 * unsubscribe handle.
 */
export type FollowSession = (
    sessionId: string,
    onEvent: (event: FollowedSessionEvent) => void,
) => () => void;

/**
 * The session the client has open. A deleted one stays named until another
 * session opens, so that its page can tell deletion from loading.
 */
type OpenSessionSlot =
    | { case: "closed" }
    | { case: "open"; sessionId: string }
    | { case: "deleted"; sessionId: string };

interface NewSessionInput {
    createSession: (settings?: SessionSettings) => Promise<string>;
    followSession: FollowSession;
    target: TurnTarget;
    settings: SessionSettings;
    submittedSettings: SessionSettings;
    content: string;
    /** Aborts once the user leaves the stage that asked for the session. */
    signal: AbortSignal;
}

/** Whether the created session opened or runs its first turn unseen. */
type NewSessionOutcome =
    | { case: "opened"; sessionId: string }
    | { case: "abandoned"; sessionId: string };

/**
 * The open session and the composer drafts of every session. An edit the
 * session cannot take in its current state changes nothing, and it shows as a
 * toast like a failed action does.
 */
export interface ActiveSessionState extends SessionView {
    openSession: OpenSessionSlot;
    /** Session-local model pick for the currently open session. */
    openSessionPicked: PickedModel | null;
    /** Explicit model pick for the New Session draft stage. */
    newSessionModel: ModelChoice | null;
    /** Model carried from an open session on explicit New Session navigation. */
    carriedModel: ModelChoice | null;
    /** Composer text by session id, `""` for the session not created yet. */
    drafts: Record<string, string>;
    /** Request settings by session id, `""` for the session not created yet. */
    sessionSettings: Record<string, SessionSettings>;
    setOpenSessionPicked: (picked: PickedModel | null) => void;
    setNewSessionModel: (choice: ModelChoice) => void;
    carryModel: (choice: ModelChoice | null) => void;
    clearNewSessionModel: () => void;
    setDraft: (sessionKey: string, text: string) => void;
    loadDraft: (sessionKey: string) => Promise<void>;
    flushDrafts: () => void;
    setSessionSettings: (sessionKey: string, settings: SessionSettings) => void;
    loadSessionSettings: (sessionKey: string) => Promise<void>;
    /**
     * Creates a session and asks its first question `content`. The session
     * opens unless the user went elsewhere before it was created.
     */
    startNewSession: (input: NewSessionInput) => Promise<NewSessionOutcome>;
    open: (sessionId: string, followSession: FollowSession) => void;
    retryLoad: () => void;
    submit: (text: string, target: TurnTarget) => void;
    steer: (text: string, target: TurnTarget) => void;
    regenerate: (questionId: string, target: TurnTarget) => void;
    stop: () => void;
    /** Asks for control of a session another client may be writing in. */
    takeControl: () => void;
    selectLeaf: (messageId: string) => void;
    rewind: (questionId: string) => void;
    cancelRewind: () => void;
    setLabel: (messageId: string, label: string) => void;
    /** Shows step `stepId` in the right pane. */
    openStep: (stepId: string) => void;
    openCode: (code: string, language: string) => void;
    /** Shows the pane of `mode`, or closes it when it is already shown. */
    togglePane: (mode: "tree" | "params") => void;
    closePane: () => void;
    /** The session tree; the same rows until `status.treeRevision` grows. */
    tree: () => readonly TreeRow[];
    /** Closes the open session, if any; drafts stay. */
    reset: () => void;
    /**
     * Drops what the client keeps for a deleted session: its view when it is
     * open, its unsent draft, and its request choices.
     */
    forget: (sessionId: string) => void;
}
