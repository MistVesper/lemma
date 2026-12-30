import { useRef, useState } from "react";

/** Runs `leave` at once, or once the edits are saved or given up. */
export type GuardLeave = (leave: () => void) => void;

/** The edits of one form that leaving it could lose. */
export interface UnsavedEdits {
    /** Whether there are any at the time of the call. */
    exist: () => boolean;
    /** Saves them; resolves whether all of them are stored. */
    save: () => Promise<boolean>;
    /** Gives them up. */
    discard: () => void;
}

/** What `UnsavedChangesGuard` needs to ask about the edits of one form. */
interface UnsavedGuard {
    edits: UnsavedEdits;
    /** The leave that waits for the user's answer. */
    pendingLeave: (() => void) | null;
    onSettle: () => void;
}

type UnsavedGuardState =
    | { case: "idle" }
    | { case: "saving"; attemptId: number }
    | { case: "confirming"; leave: () => void };

const IDLE: UnsavedGuardState = { case: "idle" };

/**
 * Saves `edits` before their form is left, and holds the leave back once they
 * cannot be saved. A newer leave takes the place of one whose save still runs.
 * Pass `guardLeave` to the controls that leave the form, and `guard` to
 * `UnsavedChangesGuard`.
 */
export function useUnsavedGuard(edits: UnsavedEdits): {
    guardLeave: GuardLeave;
    guard: UnsavedGuard;
} {
    const [state, setState] = useState<UnsavedGuardState>(IDLE);
    const latestAttempt = useRef(0);

    const saveThenLeave = async (attemptId: number, leave: () => void) => {
        setState({ case: "saving", attemptId });
        const saved = await edits.save();
        if (latestAttempt.current !== attemptId) {
            return;
        }
        if (saved) {
            setState(IDLE);
            leave();
        } else {
            setState({ case: "confirming", leave });
        }
    };

    return {
        guardLeave: (leave) => {
            latestAttempt.current += 1;
            if (edits.exist()) {
                void saveThenLeave(latestAttempt.current, leave);
            } else {
                setState(IDLE);
                leave();
            }
        },
        guard: {
            edits,
            pendingLeave: state.case === "confirming" ? state.leave : null,
            onSettle: () => setState(IDLE),
        },
    };
}
