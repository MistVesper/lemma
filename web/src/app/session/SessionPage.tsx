import { useNavigate, useOutletContext, useParams } from "react-router";

import { ActiveSessionView, NewSessionStage } from "@/features/agent";
import { useProviders } from "@/features/provider";
import type { SessionDirectoryState } from "@/features/session";

import { paths, rememberSessionPath, sessionPath } from "../route-paths";
import { useStartSession } from "./useStartSession";

/**
 * Routes between `NewSessionStage` on home and `ActiveSessionView` on
 * `/sessions/:id`.
 */
export function SessionPage() {
    const navigate = useNavigate();
    const activeId = useParams().id ?? null;
    const directoryState = useOutletContext<SessionDirectoryState>();
    const providers = useProviders((state) => state.list);
    const startSession = useStartSession();

    const openSettings = (path: string) => {
        rememberSessionPath(sessionPath(activeId));
        void navigate(path);
    };
    const openProviders = () => openSettings(paths.settingsPage("providers"));

    if (activeId === null) {
        return (
            <NewSessionStage
                directoryControl={{
                    directory: directoryState.directory,
                    recentDirectories: directoryState.recentDirectories,
                    canPickDirectory: directoryState.canPickDirectory,
                    onSelectDirectory: directoryState.selectDirectory,
                    onPickDirectory: directoryState.pickDirectory,
                }}
                providers={providers}
                onOpenProviders={openProviders}
                onSessionCreated={(id) => {
                    void navigate(paths.session(id));
                }}
            />
        );
    }

    return (
        <ActiveSessionView
            key={activeId}
            sessionId={activeId}
            directory={directoryState.directory}
            providers={providers}
            onOpenProviders={openProviders}
            onOpenProvider={(providerId) =>
                openSettings(paths.providerSettings(providerId))
            }
            onNewSession={startSession}
        />
    );
}
