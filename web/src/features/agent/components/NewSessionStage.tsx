import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ModelProviderGroup, ParamCatalogItem } from "@/features/provider";
import { errorText } from "@/i18n/error-text";
import { toast, Wordmark } from "@/ui";

import { adoptDraftRequest } from "../session-request";
import { useActiveSessionStore } from "../store";
import { useModelSelection } from "../useModelSelection";
import type { ModelSelection } from "../useModelSelection";
import { useSessionRequest } from "../useSessionRequest";
import { ComposerPlusMenu } from "./ComposerPlusMenu";
import { ModelPickerPopover } from "./ModelPickerPopover";
import { SessionComposer } from "./SessionComposer";
import { SessionDirectoryPicker } from "./SessionDirectoryPicker";
import type { SessionDirectoryControl } from "./SessionDirectoryPicker";

export interface NewSessionStageProps {
    directoryControl: SessionDirectoryControl;
    modelOptions: ModelSelection[];
    providers: ModelProviderGroup[];
    paramCatalog: readonly ParamCatalogItem[];
    onOpenProviders: () => void;
    onCreateSession: (directory?: string) => Promise<string>;
    onSessionCreated?: ((sessionId: string) => void) | undefined;
}

/** Centered home stage for composing the first message of a new session. */
export function NewSessionStage({
    directoryControl,
    modelOptions,
    providers,
    paramCatalog,
    onOpenProviders,
    onCreateSession,
    onSessionCreated,
}: NewSessionStageProps) {
    const { t } = useTranslation();
    const [creating, setCreating] = useState(false);
    const { model, selectModel } = useModelSelection(modelOptions);
    const request = useSessionRequest("", providers, paramCatalog, model);
    const [modelPickerOpen, setModelPickerOpen] = useState(false);

    const handleSubmit =
        model === null
            ? undefined
            : (text: string) => {
                  setCreating(true);
                  void (async () => {
                      try {
                          const target = request.turnTarget(model);
                          const createdId = await onCreateSession(
                              directoryControl.directory,
                          );
                          adoptDraftRequest(createdId);
                          const store = useActiveSessionStore.getState();
                          store.beginCreatedSession(createdId);
                          store.setDraft(createdId, text);
                          const turn = store.send(target, text);
                          onSessionCreated?.(createdId);
                          await turn;
                      } catch (error) {
                          toast.error(errorText(error, t));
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
                    disabled={model === null}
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
