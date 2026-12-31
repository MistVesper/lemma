import { Navigate, useNavigate, useParams } from "react-router";

import { ActiveSessionView } from "@/features/agent/components/ActiveSessionView";
import { NewSessionStage } from "@/features/agent/components/NewSessionStage";
import { useActiveSessionStore } from "@/features/agent/store";
import { useProviders } from "@/features/provider/store";
import { SessionDirectoryBadge } from "@/features/session/components/SessionDirectoryBadge";
import { SessionDirectoryPicker } from "@/features/session/components/SessionDirectoryPicker";
import { createSession, followSession } from "@/features/session/store";
import { useNewSessionDirectories } from "@/features/session/useSessionDirectories";
import { mapReady, readyValue } from "@/store/loaded-hook";

import { paths, rememberSessionPath, sessionPath } from "../route-paths";
import { useStartSession } from "./useStartSession";

/**
 * Routes between `NewSessionStage` on home and `ActiveSessionView` on
 * `/sessions/:id`, and leaves the page of a session that any client deleted.
 */
export function SessionPage() {
    const navigate = useNavigate();
    const activeId = useParams().id ?? null;
    const openSession = useActiveSessionStore((state) => state.openSession);
    const { data, refresh } = useProviders((state) => ({
        data: state.data,
        refresh: state.refresh,
    }));
    const providers = mapReady(data, ({ list }) => list);
    const defaultModel = readyValue(data)?.defaultModel;
    const retryProviders = () => void refresh();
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
                defaultModel={defaultModel}
                onRetryProviders={retryProviders}
                createSession={(settings) =>
                    createSession(directories, settings)
                }
                followSession={followSession}
                directoryControl={<SessionDirectoryPicker />}
                onOpenProviders={openProviders}
                onSessionCreated={(id) => {
                    void navigate(paths.session(id));
                }}
            />
        );
    }

    if (openSession.case === "deleted" && openSession.sessionId === activeId) {
        return (
            <Navigate
                to={paths.home}
                replace
            />
        );
    }

    return (
        <ActiveSessionView
            key={activeId}
            sessionId={activeId}
            providers={providers}
            defaultModel={defaultModel}
            onRetryProviders={retryProviders}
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
