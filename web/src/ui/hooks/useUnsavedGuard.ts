import { useState } from "react";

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
export interface UnsavedGuard {
    edits: UnsavedEdits;
    /** The leave that waits for the user's answer. */
    pendingLeave: (() => void) | null;
    onSettle: () => void;
}

/**
 * Saves `edits` before their form is left, and holds the leave back once they
 * cannot be saved: pass `guardLeave` to the controls that leave the form, and
 * `guard` to `UnsavedChangesGuard`.
 */
export function useUnsavedGuard(edits: UnsavedEdits): {
    guardLeave: GuardLeave;
    guard: UnsavedGuard;
} {
    const [pendingLeave, setPendingLeave] = useState<(() => void) | null>(null);

    const saveThenLeave = async (leave: () => void) => {
        if (await edits.save()) {
            leave();
        } else {
            setPendingLeave(() => leave);
        }
    };

    return {
        guardLeave: (leave) => {
            if (edits.exist()) {
                void saveThenLeave(leave);
            } else {
                leave();
            }
        },
        guard: { edits, pendingLeave, onSettle: () => setPendingLeave(null) },
    };
}
