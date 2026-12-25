import { useState } from "react";

/** Runs `leave` at once, or once the user agrees to discard unsaved edits. */
export type GuardLeave = (leave: () => void) => void;

/** What `UnsavedChangesGuard` needs to ask about the edits of one form. */
export interface UnsavedGuard {
    /** Whether leaving the form would lose edits. */
    unsaved: boolean;
    /** The leave that waits for the user's answer. */
    pendingLeave: (() => void) | null;
    onSettle: () => void;
}

/**
 * Holds back leaving a form while it has `unsaved` edits: pass `guardLeave` to
 * the controls that leave it, and `guard` to `UnsavedChangesGuard`.
 */
export function useUnsavedGuard(unsaved: boolean): {
    guardLeave: GuardLeave;
    guard: UnsavedGuard;
} {
    const [pendingLeave, setPendingLeave] = useState<(() => void) | null>(null);

    return {
        guardLeave: (leave) => {
            if (unsaved) {
                setPendingLeave(() => leave);
            } else {
                leave();
            }
        },
        guard: { unsaved, pendingLeave, onSettle: () => setPendingLeave(null) },
    };
}
