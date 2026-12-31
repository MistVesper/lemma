import { useCallback } from "react";
import { useNavigate, useParams } from "react-router";

import { useActiveSessionStore } from "@/features/agent/store";
import { resolveOpenSessionModel } from "@/features/agent/useModelSelection";
import { useProviderStore } from "@/features/provider/store";
import { readyValue } from "@/store/loaded-hook";
import { useSidebar } from "@/ui/hooks/useSidebar";

import { paths } from "../route-paths";

/**
 * Closes the mobile sidebar, carries the open session's model when leaving an
 * active session, and opens the home view for a new session.
 */
export function useStartSession(): () => void {
    const navigate = useNavigate();
    const activeId = useParams().id ?? null;
    const { setOpenMobile } = useSidebar();
    return useCallback(() => {
        if (activeId !== null) {
            const session = useActiveSessionStore.getState();
            if (
                session.openSession.case === "open" &&
                session.openSession.sessionId === activeId
            ) {
                const catalog = readyValue(useProviderStore.getState().data);
                const current = resolveOpenSessionModel(
                    catalog?.list ?? [],
                    session.status.lastModel,
                    session.openSessionPicked,
                    catalog?.defaultModel,
                );
                session.carryModel(current);
            }
        }
        setOpenMobile(false);
        void navigate(paths.home);
    }, [activeId, navigate, setOpenMobile]);
}
