import { useEffect } from "react";
import { Outlet, useMatch } from "react-router";

import { forgetSession } from "@/features/agent/store";
import { subscribeDeletedSessions } from "@/features/session/session-followers";
import { SidebarProvider } from "@/ui/primitives/sidebar";

import { useStoredSidebar } from "./useStoredSidebar";

const NOOP = () => {};

/**
 * The root layout route of the app. It holds the sidebar state across the
 * layouts below, keeping the sidebar open on the settings routes, and drops
 * what the client keeps for each session that any client deletes.
 */
export function AppLayout() {
    const pinned = useMatch("/settings/*") !== null;
    const sidebar = useStoredSidebar();

    useEffect(
        () =>
            subscribeDeletedSessions((sessionIds) => {
                for (const sessionId of sessionIds) {
                    forgetSession(sessionId);
                }
            }),
        [],
    );

    return (
        <div className="animate-in duration-slow ease-enter fade-in-0">
            <SidebarProvider
                open={sidebar.open || pinned}
                onOpenChange={pinned ? NOOP : sidebar.storeOpen}
                className="h-dvh"
            >
                <Outlet />
            </SidebarProvider>
        </div>
    );
}
