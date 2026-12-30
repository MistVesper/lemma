import type { TreeRow } from "@/gen/surface/TreeRow";
import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { Session } from "@/gen/wire/Session";

import type { SessionView } from "./session-view";

/**
 * Subscribes to listed updates of `sessionId` and returns an unsubscribe
 * handle.
 */
export type FollowSession = (
    sessionId: string,
    onRow: (session: Session) => void,
) => () => void;

/**
 * The open session and the composer drafts of every session. An edit the
 * session cannot take in its current state changes nothing, and it shows as a
 * toast like a failed action does.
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
        createSession: () => Promise<string>;
        followSession: FollowSession;
        target: TurnTarget;
        content: string;
    }) => Promise<string>;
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
    inspect: (stepId: string | null) => void;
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
