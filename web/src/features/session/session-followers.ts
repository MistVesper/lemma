import type { Session } from "@/gen/wire/Session";
import type { SessionListFrame } from "@/gen/wire/SessionListFrame";
import type { FollowedSessionEvent } from "@/store/followed-session-event";

interface SessionFollower {
    sessionId: string;
    onEvent: (event: FollowedSessionEvent) => void;
}

type DeletionListener = (sessionIds: readonly string[]) => void;

const followers = new Set<SessionFollower>();
const deletionListeners = new Set<DeletionListener>();

/** Adds a follower of `sessionId` and returns its removal. */
export function addFollower(
    sessionId: string,
    onEvent: (event: FollowedSessionEvent) => void,
): () => void {
    const follower = { sessionId, onEvent };
    followers.add(follower);
    return () => {
        followers.delete(follower);
    };
}

/**
 * Calls `onDeleted` with the sessions each frame of the list reports deleted,
 * by any client, until the returned function is called.
 */
export function subscribeDeletedSessions(
    onDeleted: DeletionListener,
): () => void {
    deletionListeners.add(onDeleted);
    return () => {
        deletionListeners.delete(onDeleted);
    };
}

/**
 * Tells every follower and deletion listener what `frame` changed, including
 * previously listed sessions that vanished from a reconnect `reset` frame.
 */
export function deliverFrame(
    { reset, sessions, deleted }: SessionListFrame,
    previous?: readonly { session: Session }[],
): void {
    const removed = allDeletedIds(reset, sessions, deleted, previous);
    for (const session of sessions) {
        deliver(session.id, { case: "updated", session });
    }
    for (const sessionId of removed) {
        deliver(sessionId, { case: "deleted" });
    }
    if (removed.length > 0) {
        for (const onDeleted of deletionListeners) {
            onDeleted(removed);
        }
    }
}

function allDeletedIds(
    reset: boolean,
    sessions: readonly Session[],
    deleted: readonly string[],
    previous: readonly { session: Session }[] | undefined,
): readonly string[] {
    if (!reset || previous === undefined) {
        return deleted;
    }
    const kept = new Set(sessions.map(({ id }) => id));
    const vanished = previous
        .map(({ session }) => session.id)
        .filter((id) => !kept.has(id) && !deleted.includes(id));
    return vanished.length === 0 ? deleted : [...deleted, ...vanished];
}

function deliver(deliveredId: string, event: FollowedSessionEvent): void {
    for (const { sessionId, onEvent } of followers) {
        if (sessionId === deliveredId) {
            onEvent(event);
        }
    }
}
