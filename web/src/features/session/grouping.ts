import { timestampMs } from "@bufbuild/protobuf/wkt";

import type { Session } from "@/gen/lemma/v1/session_pb";
import { formatClockTime } from "@/ui";

export interface DirectoryGroup {
    directory: string;
    items: Session[];
}

export const VISIBLE_SESSION_LIMIT = 4;
const COLLAPSE_THRESHOLD = 5;

/**
 * Groups sessions by bound directory (`""` for default workspace), newest
 * activity first.
 */
export function groupSessions(sessions: readonly Session[]): DirectoryGroup[] {
    const byDirectory = new Map<string, Session[]>();
    const sorted = sessions.toSorted(
        (a, b) => sessionUpdatedMs(b) - sessionUpdatedMs(a),
    );
    for (const session of sorted) {
        const key = session.directory ?? "";
        const items = byDirectory.get(key);
        if (items === undefined) {
            byDirectory.set(key, [session]);
        } else {
            items.push(session);
        }
    }
    return Array.from(byDirectory, ([directory, items]) => ({
        directory,
        items,
    }));
}

/** Milliseconds since the epoch of the session's last activity; 0 when unknown. */
export function sessionUpdatedMs(session: Session): number {
    return session.updatedAt === undefined ? 0 : timestampMs(session.updatedAt);
}

/** Terminal path segment of `directory`, or `defaultLabel` when unbound. */
export function directoryBasename(
    directory: string,
    defaultLabel: string,
): string {
    if (directory === "") {
        return defaultLabel;
    }
    return (
        directory.split(/[\\/]/u).findLast((part) => part !== "") ?? directory
    );
}

/**
 * Slices a directory group's sessions unless at most five exist or `expanded`
 * is true.
 */
export function visibleDirectorySessions(
    items: Session[],
    expanded: boolean,
): { visible: Session[]; hiddenCount: number } {
    if (items.length <= COLLAPSE_THRESHOLD || expanded) {
        return { visible: items, hiddenCount: 0 };
    }
    return {
        visible: items.slice(0, VISIBLE_SESSION_LIMIT),
        hiddenCount: items.length - VISIBLE_SESSION_LIMIT,
    };
}

function pad2(value: number): string {
    return String(value).padStart(2, "0");
}

/**
 * Compact local timestamp (`HH:mm` today, `MM-DD` same year, `YYYY-MM-DD`
 * older).
 */
export function formatSessionTime(
    updatedAtMs: number,
    nowMs = Date.now(),
): string {
    if (updatedAtMs <= 0) {
        return "";
    }
    const date = new Date(updatedAtMs);
    const now = new Date(nowMs);
    const sameYear = date.getFullYear() === now.getFullYear();
    const sameDay =
        sameYear &&
        date.getMonth() === now.getMonth() &&
        date.getDate() === now.getDate();
    if (sameDay) {
        return formatClockTime(updatedAtMs);
    }
    const monthDay = `${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`;
    return sameYear ? monthDay : `${date.getFullYear()}-${monthDay}`;
}
