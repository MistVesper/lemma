import type { Session } from "@/gen/wire/Session";

/** What the session list stream tells a follower of one session. */
export type FollowedSessionEvent =
    | { case: "updated"; session: Session }
    | { case: "deleted" };
