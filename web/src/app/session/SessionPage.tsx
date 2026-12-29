import { useNavigate, useParams } from "react-router";

import { ActiveSessionView } from "@/features/agent/components/ActiveSessionView";
import { NewSessionStage } from "@/features/agent/components/NewSessionStage";
import { useProviders } from "@/features/provider/useProviders";
import { SessionDirectoryBadge } from "@/features/session/components/SessionDirectoryBadge";
import { SessionDirectoryPicker } from "@/features/session/components/SessionDirectoryPicker";
import { followSession } from "@/features/session/store";
import { useNewSessionDirectories } from "@/features/session/useSessionDirectories";
import { createSession } from "@/features/session/useSessions";

import { paths, rememberSessionPath, sessionPath } from "../route-paths";
import { useStartSession } from "./useStartSession";

/**
 * Routes between `NewSessionStage` on home and `ActiveSessionView` on
 * `/sessions/:id`.
 */
export function SessionPage() {
    const navigate = useNavigate();
    const activeId = useParams().id ?? null;
    const providers = useProviders((state) => state.list);
    const { directories } = useNewSessionDirectories();
    const startSession = useStartSession();

    const openSettings = (path: string) => {
        rememberSessionPath(sessionPath(activeId));
        void navigate(path);
    };
    const openProviders = () => openSettings(paths.settingsPage("providers"));

    if (activeId === null) {
        return (
            <NewSessionStage
                providers={providers}
                createSession={() => createSession(directories)}
                followSession={followSession}
                directoryControl={<SessionDirectoryPicker />}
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
            providers={providers}
            followSession={followSession}
            renderDirectoryControl={(editable) => (
                <SessionDirectoryBadge
                    sessionId={activeId}
                    editable={editable}
                />
            )}
            onOpenProviders={openProviders}
            onOpenProvider={(providerId) =>
                openSettings(paths.providerSettings(providerId))
            }
            onNewSession={startSession}
        />
    );
}
