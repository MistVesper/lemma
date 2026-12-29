import { useEffect } from "react";
import { Outlet, useNavigate, useParams } from "react-router";

import { isShortcutIgnored } from "@/ui/lib/shortcut";

import { paths } from "../route-paths";
import { ShellFrame } from "../shell/ShellFrame";
import { SessionSidebar } from "./SessionSidebar";

/** The layout route of home and the sessions, owning the Ctrl/Cmd+N shortcut. */
export function SessionLayout() {
    const navigate = useNavigate();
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
                void navigate(paths.home);
            }
        };
        window.addEventListener("keydown", handleKeyDown);
        return () => window.removeEventListener("keydown", handleKeyDown);
    }, [navigate]);

    return (
        <ShellFrame sidebar={<SessionSidebar activeId={activeId} />}>
            <Outlet />
        </ShellFrame>
    );
}
