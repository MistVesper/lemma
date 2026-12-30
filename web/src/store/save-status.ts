/** What a page tells about its saves; `causes` holds the error of each key. */
export type SaveStatus =
    | { state: "idle" }
    | { state: "saving" }
    | { state: "saved" }
    | { state: "failed"; causes: ReadonlyMap<string, unknown> };

type Timer = ReturnType<typeof setTimeout>;

/**
 * What the status pill holds on screen apart from the recorded failures. The
 * `timer` of `saved` hides it, or shows `saving` once another save runs.
 */
export type PillPhase =
    | { case: "none" }
    | { case: "delaySaving"; timer: Timer }
    | { case: "saving"; since: number; settleTimer?: Timer }
    | { case: "saved"; timer: Timer };

type Failures = ReadonlyMap<string, { cause: unknown }>;

export const IDLE_STATUS: SaveStatus = { state: "idle" };
const SAVING: SaveStatus = { state: "saving" };
const SAVED: SaveStatus = { state: "saved" };

/** The status to show, which stays `shown` itself while nothing changed. */
export function statusOf(
    pill: PillPhase,
    failures: Failures,
    shown: SaveStatus,
): SaveStatus {
    if (pill.case === "saving") {
        return SAVING;
    }
    if (failures.size === 0) {
        return pill.case === "saved" ? SAVED : IDLE_STATUS;
    }
    if (shown.state === "failed" && hasCauses(shown.causes, failures)) {
        return shown;
    }
    const causes = new Map(
        [...failures].map(([key, { cause }]) => [key, cause]),
    );
    return { state: "failed", causes };
}

export function clearTimers(pill: PillPhase): void {
    switch (pill.case) {
        case "none":
            break;
        case "saving":
            clearTimeout(pill.settleTimer);
            break;
        case "delaySaving":
        case "saved":
            clearTimeout(pill.timer);
            break;
    }
}

function hasCauses(
    causes: ReadonlyMap<string, unknown>,
    failures: Failures,
): boolean {
    return (
        causes.size === failures.size &&
        [...failures].every(
            ([key, { cause }]) => causes.has(key) && causes.get(key) === cause,
        )
    );
}
