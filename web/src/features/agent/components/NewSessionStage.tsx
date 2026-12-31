import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { Provider } from "@/gen/wire/Provider";
import type { SessionSettings } from "@/gen/wire/SessionSettings";
import { showFailureToast } from "@/store/failure-toast";
import type { Loadable } from "@/store/loaded-hook";
import { pickModel } from "@/surface/surface";
import { Wordmark } from "@/ui/composites/Wordmark";

import type { FollowSession } from "../active-session-state";
import { offeredProviders } from "../offered-models";
import { useActiveSessionStore } from "../store";
import { useSessionRequest } from "../useSessionRequest";
import type { PreparedTurn } from "../useSessionRequest";
import { AgentComposer } from "./AgentComposer";

interface NewSessionStageProps {
    providers: Loadable<readonly Provider[]>;
    defaultModel: ModelChoice | undefined;
    onRetryProviders: () => void;
    createSession: (settings?: SessionSettings) => Promise<string>;
    followSession: FollowSession;
    directoryControl: ReactNode;
    onOpenProviders: () => void;
    onSessionCreated?: ((sessionId: string) => void) | undefined;
}

/** `failures` counts the creations of this stage that failed so far. */
type CreationState =
    | { case: "composing"; failures: number }
    | { case: "creating"; failures: number };

/**
 * Centered home stage for composing the first message of a new session. The
 * composer is disabled while a session is created and takes focus back when the
 * creation fails. A creation outlives the stage without opening its session.
 */
export function NewSessionStage({
    providers,
    defaultModel,
    onRetryProviders,
    createSession,
    followSession,
    directoryControl,
    onOpenProviders,
    onSessionCreated,
}: NewSessionStageProps) {
    const { t } = useTranslation();
    const [creation, setCreation] = useState<CreationState>({
        case: "composing",
        failures: 0,
    });
    const attemptRef = useRef<AbortController | null>(null);
    const newSessionModel = useActiveSessionStore(
        (state) => state.newSessionModel,
    );
    const carriedModel = useActiveSessionStore((state) => state.carriedModel);
    const setNewSessionModel = useActiveSessionStore(
        (state) => state.setNewSessionModel,
    );
    const offered = offeredProviders(providers);
    const preferred = newSessionModel ?? carriedModel ?? undefined;
    const model = useMemo(
        () => pickModel(offered, preferred, defaultModel),
        [offered, preferred, defaultModel],
    );
    const request = useSessionRequest("", offered, model);
    const { prepareTurn } = request;
    const creating = creation.case === "creating";

    useEffect(
        () => () => {
            attemptRef.current?.abort();
            attemptRef.current = null;
        },
        [],
    );

    const create = async (content: string, prepared: PreparedTurn) => {
        const attempt = new AbortController();
        attemptRef.current = attempt;
        const { failures } = creation;
        setCreation({ case: "creating", failures });
        const finish = (failuresNow: number) => {
            if (!attempt.signal.aborted) {
                attemptRef.current = null;
                setCreation({ case: "composing", failures: failuresNow });
            }
        };
        try {
            const outcome = await useActiveSessionStore
                .getState()
                .startNewSession({
                    createSession,
                    followSession,
                    target: prepared.target,
                    settings: prepared.settings,
                    submittedSettings: prepared.submittedSettings,
                    content,
                    signal: attempt.signal,
                });
            finish(failures);
            switch (outcome.case) {
                case "opened":
                    onSessionCreated?.(outcome.sessionId);
                    break;
                case "abandoned":
                    break;
            }
        } catch (error) {
            showFailureToast(error, t);
            finish(failures + 1);
        }
    };

    const handleSubmit =
        prepareTurn === undefined
            ? undefined
            : (text: string) => {
                  if (attemptRef.current === null) {
                      void create(text, prepareTurn());
                  }
              };

    return (
        <div className="flex min-h-0 flex-1 flex-col items-center justify-center px-4 pb-12 md:px-6">
            <div className="flex w-full max-w-192 flex-col items-center gap-6">
                <Wordmark
                    size="hero"
                    label={t("common.appName")}
                />
                <AgentComposer
                    sessionKey=""
                    providers={providers}
                    onRetryProviders={onRetryProviders}
                    model={model}
                    onSelectModel={setNewSessionModel}
                    request={request}
                    onOpenProviders={onOpenProviders}
                    onSubmit={handleSubmit}
                    streaming={creating}
                    focusTrigger={creation.failures}
                    disabled={prepareTurn === undefined || creating}
                    footerControls={directoryControl}
                />
            </div>
        </div>
    );
}
