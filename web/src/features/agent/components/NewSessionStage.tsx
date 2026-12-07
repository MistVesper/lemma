import { toast, Wordmark } from "@lemma/ui";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { errorText } from "@/i18n/error-text";

import { useActiveSessionStore } from "../store";
import { useModelSelection } from "../useModelSelection";
import type { ModelSelection } from "../useModelSelection";
import { SessionComposer } from "./SessionComposer";
import type { SessionProviderGroup } from "./SessionComposer";
import { SessionDirectoryPicker } from "./SessionDirectoryPicker";
import type { SessionDirectoryControl } from "./SessionDirectoryPicker";

export interface NewSessionStageProps {
    directoryControl: SessionDirectoryControl;
    modelOptions: ModelSelection[];
    providers: SessionProviderGroup[];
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
    const [modelPickerOpen, setModelPickerOpen] = useState(false);

    const handleSubmit =
        model === null
            ? undefined
            : (text: string) => {
                  setCreating(true);
                  void (async () => {
                      try {
                          const createdId = await onCreateSession(
                              directoryControl.directory,
                          );
                          const state = useActiveSessionStore.getState();
                          state.beginCreatedSession(createdId);
                          await state.send(model.providerId, model.model, text);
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
                    model={model}
                    providers={providers}
                    modelPickerOpen={modelPickerOpen}
                    onModelPickerOpenChange={setModelPickerOpen}
                    onSelectModel={selectModel}
                    onOpenProviders={onOpenProviders}
                    directorySlot={
                        <SessionDirectoryPicker
                            directoryControl={directoryControl}
                        />
                    }
                />
            </div>
        </div>
    );
}
