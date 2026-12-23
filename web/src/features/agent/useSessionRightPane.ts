import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { isShortcutIgnored } from "@/ui";

import type { ClientMessage } from "./client-message";
import type { ActiveRightPane } from "./components/SessionRightPane";
import type { Conversation } from "./conversation";
import { buildSessionTree } from "./session-tree";
import type { SessionTreeRow } from "./session-tree";
import type { TurnStep } from "./step-details";

type RightPaneState =
    | { mode: "closed" }
    | { mode: "step"; sessionId: string; stepId: string }
    | { mode: "code"; sessionId: string; code: string; language: string }
    | { mode: "tree" | "params"; sessionId: string };

export interface SessionRightPaneController {
    activePane: ActiveRightPane | undefined;
    inspectedStepId: string | undefined;
    treeRows: SessionTreeRow[];
    isTreeOpen: boolean;
    isParamsOpen: boolean;
    openStep: (stepId: string) => void;
    openCode: (code: string, language: string) => void;
    toggleTree: () => void;
    toggleParams: () => void;
    close: () => void;
}

const EMPTY_TREE = { rows: [] as SessionTreeRow[], pathCount: 0 };

/**
 * Manages the active session's right-pane drawer state and `Cmd/Ctrl+K` tree
 * toggle shortcut, computing `buildSessionTree` over the settled `messages` and
 * `treeLeafId` lazily only while the tree drawer is open.
 */
export function useSessionRightPane(
    sessionId: string,
    conversation: Conversation,
    messages: readonly ClientMessage[],
    treeLeafId: string | undefined,
): SessionRightPaneController {
    const [pane, setPane] = useState<RightPaneState>({ mode: "closed" });
    const { t } = useTranslation();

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

    const matchesSession =
        pane.mode !== "closed" && pane.sessionId === sessionId;
    const isTreeOpen = matchesSession && pane.mode === "tree";
    const isParamsOpen = matchesSession && pane.mode === "params";
    const stepId =
        matchesSession && pane.mode === "step" ? pane.stepId : undefined;

    const tree = useMemo(
        () =>
            isTreeOpen ? buildSessionTree(messages, treeLeafId, t) : EMPTY_TREE,
        [isTreeOpen, messages, treeLeafId, t],
    );

    const inspectedStep = useMemo((): TurnStep | null => {
        if (stepId === undefined) {
            return null;
        }
        const { settledTurns, liveTurn } = conversation;
        const inLive = liveTurn?.steps.find((step) => step.id === stepId);
        if (inLive !== undefined) {
            return inLive;
        }
        for (const turn of settledTurns) {
            const found = turn.steps.find((step) => step.id === stepId);
            if (found !== undefined) {
                return found;
            }
        }
        return null;
    }, [stepId, conversation]);

    let activePane: ActiveRightPane | undefined;
    if (matchesSession && pane.mode === "step" && inspectedStep !== null) {
        activePane = { mode: "step", step: inspectedStep };
    } else if (matchesSession && pane.mode === "code") {
        activePane = { mode: "code", code: pane.code, language: pane.language };
    } else if (isTreeOpen) {
        activePane = { mode: "tree", ...tree };
    } else if (isParamsOpen) {
        activePane = { mode: "params" };
    }

    const openStep = useCallback(
        (nextStepId: string) =>
            setPane({ mode: "step", sessionId, stepId: nextStepId }),
        [sessionId],
    );
    const openCode = useCallback(
        (code: string, language: string) =>
            setPane({ mode: "code", sessionId, code, language }),
        [sessionId],
    );
    const toggleTree = useCallback(
        () => setPane((current) => togglePane(current, "tree", sessionId)),
        [sessionId],
    );
    const toggleParams = useCallback(
        () => setPane((current) => togglePane(current, "params", sessionId)),
        [sessionId],
    );
    const close = useCallback(() => setPane({ mode: "closed" }), []);

    return {
        activePane,
        inspectedStepId: inspectedStep?.id,
        treeRows: tree.rows,
        isTreeOpen,
        isParamsOpen,
        openStep,
        openCode,
        toggleTree,
        toggleParams,
        close,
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
