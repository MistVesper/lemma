import { useEffect } from "react";
import { Outlet, useParams } from "react-router";

import { isShortcutIgnored } from "@/ui/lib/shortcut";

import { ShellFrame } from "../shell/ShellFrame";
import { SessionSidebar } from "./SessionSidebar";
import { useStartSession } from "./useStartSession";

/** The layout route of home and the sessions, owning the Ctrl/Cmd+N shortcut. */
export function SessionLayout() {
    const startSession = useStartSession();
    const activeId = useParams().id ?? null;

    useEffect(() => {
        const handleKeyDown = (event: KeyboardEvent) => {
            if (
                !isShortcutIgnored(event) &&
                (event.ctrlKey || event.metaKey) &&
                !event.shiftKey &&
                !event.altKey &&
                event.key.toLowerCase() === "n"
            ) {
                event.preventDefault();
                startSession();
            }
        };
        window.addEventListener("keydown", handleKeyDown);
        return () => window.removeEventListener("keydown", handleKeyDown);
    }, [startSession]);

    return (
        <ShellFrame sidebar={<SessionSidebar activeId={activeId} />}>
            <Outlet />
        </ShellFrame>
    );
}
