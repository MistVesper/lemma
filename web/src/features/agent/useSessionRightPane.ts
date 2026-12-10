import { isShortcutIgnored } from "@lemma/ui";
import { useEffect, useState } from "react";

import type { ConversationTurn } from "./active-path";
import type { ActiveRightPane } from "./components/SessionRightPane";
import type { SessionTreeRow } from "./session-tree";

type RightPaneState =
    | { mode: "closed" }
    | { mode: "step"; sessionId: string; stepId: string }
    | { mode: "code"; sessionId: string; code: string; language: string }
    | { mode: "tree" | "params"; sessionId: string };

export interface SessionRightPaneController {
    activePane: ActiveRightPane | undefined;
    inspectedStepId: string | undefined;
    isTreeOpen: boolean;
    isParamsOpen: boolean;
    openStep: (stepId: string) => void;
    openCode: (code: string, language: string) => void;
    toggleTree: () => void;
    toggleParams: () => void;
    close: () => void;
}

/**
 * Manages the active session's right-pane drawer state, `Cmd/Ctrl+K` tree
 * toggle shortcut, and session-scoped projection into `ActiveRightPane`.
 */
export function useSessionRightPane(
    sessionId: string,
    turns: ConversationTurn[],
    tree: { rows: SessionTreeRow[]; pathCount: number },
): SessionRightPaneController {
    const [pane, setPane] = useState<RightPaneState>({ mode: "closed" });

    useEffect(() => {
        const handleKeyDown = (event: KeyboardEvent) => {
            if (
                !isShortcutIgnored(event) &&
                (event.metaKey || event.ctrlKey) &&
                !event.altKey &&
                !event.shiftKey &&
                event.key.toLowerCase() === "k"
            ) {
                event.preventDefault();
                setPane((current) => togglePane(current, "tree", sessionId));
            }
        };
        window.addEventListener("keydown", handleKeyDown);
        return () => window.removeEventListener("keydown", handleKeyDown);
    }, [sessionId]);

    const effectivePane =
        pane.mode !== "closed" && pane.sessionId === sessionId
            ? pane
            : ({ mode: "closed" } as const);
    const inspectedStep =
        effectivePane.mode === "step"
            ? turns
                  .flatMap((turn) => turn.steps)
                  .find((step) => step.id === effectivePane.stepId)
            : undefined;

    let activePane: ActiveRightPane | undefined;
    if (effectivePane.mode === "step" && inspectedStep !== undefined) {
        activePane = { mode: "step", step: inspectedStep };
    } else if (effectivePane.mode === "code") {
        activePane = {
            mode: "code",
            code: effectivePane.code,
            language: effectivePane.language,
        };
    } else if (effectivePane.mode === "tree") {
        activePane = { mode: "tree", ...tree };
    } else if (effectivePane.mode === "params") {
        activePane = { mode: "params" };
    }

    return {
        activePane,
        inspectedStepId: inspectedStep?.id,
        isTreeOpen: effectivePane.mode === "tree",
        isParamsOpen: effectivePane.mode === "params",
        openStep: (stepId) => setPane({ mode: "step", sessionId, stepId }),
        openCode: (code, language) =>
            setPane({ mode: "code", sessionId, code, language }),
        toggleTree: () =>
            setPane((current) => togglePane(current, "tree", sessionId)),
        toggleParams: () =>
            setPane((current) => togglePane(current, "params", sessionId)),
        close: () => setPane({ mode: "closed" }),
    };
}

function togglePane(
    current: RightPaneState,
    mode: "tree" | "params",
    sessionId: string,
): RightPaneState {
    return current.mode === mode && current.sessionId === sessionId
        ? { mode: "closed" }
        : { mode, sessionId };
}
