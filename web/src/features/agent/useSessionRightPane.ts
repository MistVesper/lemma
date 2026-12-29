import { useCallback, useEffect, useState } from "react";

import { isShortcutIgnored } from "@/ui/lib/shortcut";

import { selectInspectedStep } from "./session-view";
import { useActiveSessionStore } from "./store";

/** What the right pane shows besides an inspected step. */
type LocalPane =
    | { mode: "code"; code: string; language: string }
    | { mode: "tree" }
    | { mode: "params" };

export type RightPane = LocalPane | { mode: "step" };

interface SessionRightPaneController {
    pane: RightPane | undefined;
    openStep: (stepId: string) => void;
    openCode: (code: string, language: string) => void;
    toggle: (mode: "tree" | "params") => void;
    close: () => void;
}

/**
 * The right pane of the open session and its `Cmd/Ctrl+K` tree shortcut. The
 * store holds the inspected step, which the pane shows while the active path
 * has it.
 */
export function useSessionRightPane(): SessionRightPaneController {
    const [local, setLocal] = useState<LocalPane | undefined>(undefined);
    const inspect = useActiveSessionStore((state) => state.inspect);
    const inspecting = useActiveSessionStore(
        (state) => selectInspectedStep(state) !== undefined,
    );

    const openStep = useCallback(
        (stepId: string) => {
            setLocal(undefined);
            inspect(stepId);
        },
        [inspect],
    );
    const openCode = useCallback(
        (code: string, language: string) => {
            inspect(null);
            setLocal({ mode: "code", code, language });
        },
        [inspect],
    );
    const toggle = useCallback(
        (mode: "tree" | "params") => {
            inspect(null);
            setLocal((shown) => (shown?.mode === mode ? undefined : { mode }));
        },
        [inspect],
    );
    const close = useCallback(() => {
        inspect(null);
        setLocal(undefined);
    }, [inspect]);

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
                toggle("tree");
            }
        };
        window.addEventListener("keydown", handleKeyDown);
        return () => window.removeEventListener("keydown", handleKeyDown);
    }, [toggle]);

    useEffect(() => () => inspect(null), [inspect]);

    return {
        pane: local ?? (inspecting ? { mode: "step" } : undefined),
        openStep,
        openCode,
        toggle,
        close,
    };
}
