import { toast, Wordmark } from "@lemma/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ModelProviderGroup } from "@/features/provider";
import { errorText } from "@/i18n/error-text";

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
    onOpenProviders: () => void;
    onCreateSession: (directory?: string) => Promise<string>;
}

/** Centered home stage for composing the first message of a new session. */
export function NewSessionStage({
    directoryControl,
    modelOptions,
    providers,
    onOpenProviders,
    onCreateSession,
}: NewSessionStageProps) {
    const { t } = useTranslation();
    const [creating, setCreating] = useState(false);
    const { model, selectModel } = useModelSelection(modelOptions);
    const request = useSessionRequest("", providers, model);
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
                          const state = useActiveSessionStore.getState();
                          state.beginCreatedSession(createdId);
                          await state.send(target, text);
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
