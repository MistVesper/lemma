import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { Provider } from "@/gen/wire/Provider";
import { showFailureToast } from "@/store/failure-toast";
import { Wordmark } from "@/ui";

import { useActiveSessionStore } from "../store";
import { useModelSelection } from "../useModelSelection";
import { useSessionRequest } from "../useSessionRequest";
import { ComposerPlusMenu } from "./ComposerPlusMenu";
import { ModelPickerPopover } from "./ModelPickerPopover";
import { SessionComposer } from "./SessionComposer";
import { SessionDirectoryPicker } from "./SessionDirectoryPicker";
import type { SessionDirectoryControl } from "./SessionDirectoryPicker";

export interface NewSessionStageProps {
    directoryControl: SessionDirectoryControl;
    providers: readonly Provider[];
    onOpenProviders: () => void;
    onSessionCreated?: ((sessionId: string) => void) | undefined;
}

/** Centered home stage for composing the first message of a new session. */
export function NewSessionStage({
    directoryControl,
    providers,
    onOpenProviders,
    onSessionCreated,
}: NewSessionStageProps) {
    const { t } = useTranslation();
    const [creating, setCreating] = useState(false);
    const { model, selectModel } = useModelSelection(providers, undefined);
    const request = useSessionRequest("", providers, model);
    const { turnTarget } = request;
    const [modelPickerOpen, setModelPickerOpen] = useState(false);

    const handleSubmit =
        turnTarget === undefined
            ? undefined
            : (text: string) => {
                  setCreating(true);
                  void (async () => {
                      try {
                          const sessionId = await useActiveSessionStore
                              .getState()
                              .startNewSession({
                                  directory: directoryControl.directory,
                                  target: turnTarget(),
                                  content: text,
                              });
                          onSessionCreated?.(sessionId);
                      } catch (error) {
                          showFailureToast(error, t);
                      } finally {
                          setCreating(false);
                      }
                  })();
              };

    return (
        <div className="flex min-h-0 flex-1 flex-col items-center justify-center bg-background px-4 pb-12 md:px-6">
            <div className="flex w-full max-w-170 flex-col items-center gap-7">
                <Wordmark
                    size="lg"
                    label={t("common.appName")}
                />
                <SessionComposer
                    sessionKey=""
                    onSubmit={handleSubmit}
                    streaming={creating}
                    disabled={turnTarget === undefined}
                    footerStart={
                        <>
                            <ComposerPlusMenu
                                webSearchMode={request.webSearchMode}
                                builtinWebSearch={request.builtinWebSearch}
                                onWebSearchModeChange={request.setWebSearchMode}
                            />
                            <SessionDirectoryPicker
                                directoryControl={directoryControl}
                            />
                        </>
                    }
                    modelControl={
                        <ModelPickerPopover
                            open={modelPickerOpen}
                            onOpenChange={setModelPickerOpen}
                            model={model}
                            providers={providers}
                            params={request.params}
                            onSelectModel={selectModel}
                            onChangeParam={request.setParam}
                            onOpenProviders={onOpenProviders}
                        />
                    }
                />
            </div>
        </div>
    );
}
