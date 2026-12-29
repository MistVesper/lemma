import { useNavigate, useParams } from "react-router";

import { ActiveSessionView, NewSessionStage } from "@/features/agent";
import { useProviders } from "@/features/provider";
import {
    SessionDirectoryBadge,
    SessionDirectoryPicker,
    createSession,
    followSession,
    useNewSessionDirectories,
} from "@/features/session";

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
