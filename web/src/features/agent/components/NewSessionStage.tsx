import { useRef, useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { Provider } from "@/gen/wire/Provider";
import { showFailureToast } from "@/store/failure-toast";
import type { Loadable } from "@/store/loaded-hook";
import { Wordmark } from "@/ui/composites/Wordmark";

import type { FollowSession } from "../active-session-state";
import { offeredProviders } from "../offered-models";
import { useActiveSessionStore } from "../store";
import { useModelSelection } from "../useModelSelection";
import { useSessionRequest } from "../useSessionRequest";
import { AgentComposer } from "./AgentComposer";

interface NewSessionStageProps {
    providers: Loadable<readonly Provider[]>;
    onRetryProviders: () => void;
    createSession: () => Promise<string>;
    followSession: FollowSession;
    directoryControl: ReactNode;
    onOpenProviders: () => void;
    onSessionCreated?: ((sessionId: string) => void) | undefined;
}

/**
 * Centered home stage for composing the first message of a new session. The
 * composer is disabled while a session is created and takes focus back when the
 * creation fails.
 */
export function NewSessionStage({
    providers,
    onRetryProviders,
    createSession,
    followSession,
    directoryControl,
    onOpenProviders,
    onSessionCreated,
}: NewSessionStageProps) {
    const { t } = useTranslation();
    const [creating, setCreating] = useState(false);
    const [failures, setFailures] = useState(0);
    const inFlightRef = useRef(false);
    const offered = offeredProviders(providers);
    const { model, selectModel } = useModelSelection(offered, undefined);
    const request = useSessionRequest("", offered, model);
    const { turnTarget } = request;

    const handleSubmit =
        turnTarget === undefined
            ? undefined
            : (text: string) => {
                  if (inFlightRef.current) {
                      return;
                  }
                  inFlightRef.current = true;
                  setCreating(true);
                  void (async () => {
                      try {
                          const sessionId = await useActiveSessionStore
                              .getState()
                              .startNewSession({
                                  createSession,
                                  followSession,
                                  target: turnTarget(),
                                  content: text,
                              });
                          onSessionCreated?.(sessionId);
                      } catch (error) {
                          showFailureToast(error, t);
                          setFailures((count) => count + 1);
                      } finally {
                          inFlightRef.current = false;
                          setCreating(false);
                      }
                  })();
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
                    onSelectModel={selectModel}
                    request={request}
                    onOpenProviders={onOpenProviders}
                    onSubmit={handleSubmit}
                    streaming={creating}
                    focusTrigger={failures}
                    disabled={turnTarget === undefined || creating}
                    footerControls={directoryControl}
                />
            </div>
        </div>
    );
}
