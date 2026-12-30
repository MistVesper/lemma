import type { ListedSession } from "@/gen/surface/ListedSession";
import { formatClockTime } from "@/ui/lib/format-duration";

interface DirectoryGroup {
    directory: string;
    items: ListedSession[];
}

/**
 * Groups `sessions` by their first bound directory (`""` for default
 * workspace), keeping their order.
 */
export function groupSessions(
    sessions: readonly ListedSession[],
): DirectoryGroup[] {
    const byDirectory = new Map<string, ListedSession[]>();
    for (const listed of sessions) {
        const key = listed.session.directories[0] ?? "";
        const items = byDirectory.get(key);
        if (items === undefined) {
            byDirectory.set(key, [listed]);
        } else {
            items.push(listed);
        }
    }
    return Array.from(byDirectory, ([directory, items]) => ({
        directory,
        items,
    }));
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
