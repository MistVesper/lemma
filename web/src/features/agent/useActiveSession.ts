import { useEffect } from "react";
import { useShallow } from "zustand/react/shallow";

import { useActiveSessionStore } from "./store";
import type { ActiveSessionState } from "./store";

const selectActiveSession = (s: ActiveSessionState) => ({
    loadState: s.loadState,
    treeMessages: s.treeMessages,
    leafId: s.leafId,
    settledTurns: s.settledTurns,
    liveTurn: s.liveTurn,
    streaming: s.streaming,
    turnStartedAtMs: s.turnStartedAtMs,
    currentStep: s.currentStep,
    reconnecting: s.reconnecting,
    queuedInputs: s.queuedInputs,
    rewind: s.rewind,
    open: s.open,
    send: s.send,
    steer: s.steer,
    followUp: s.followUp,
    abort: s.abort,
    switchLeaf: s.switchLeaf,
    startRewind: s.startRewind,
    cancelRewind: s.cancelRewind,
    labelMessage: s.labelMessage,
});

type ActiveSessionViewSlice = ReturnType<typeof selectActiveSession>;

/**
 * Loads `sessionId` into the active-session store once per session change,
 * excluding `drafts` so keystrokes do not re-render the stage.
 */
export function useActiveSession(sessionId: string): ActiveSessionViewSlice {
    useEffect(() => {
        const current = useActiveSessionStore.getState();
        if (
            current.sessionId !== sessionId ||
            current.loadState.status === "loading"
        ) {
            void current.open(sessionId);
        }
    }, [sessionId]);

    return useActiveSessionStore(useShallow(selectActiveSession));
}
