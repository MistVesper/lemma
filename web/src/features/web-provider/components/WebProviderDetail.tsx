import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

import type { WebProviderKind } from "@/gen/wire/WebProviderKind";
import { showFailureToast } from "@/store/failure-toast";
import { Button, PasswordInput, SettingsField, Switch } from "@/ui";

import type { WebProvider, WebProviderPatch } from "../store";
import { isUnsavedKey } from "../unsaved-key";

const HOSTS: Partial<Record<WebProviderKind, string>> = {
    exa: "api.exa.ai",
    deepSeek: "api.deepseek.com",
};

interface WebProviderDetailProps {
    provider: WebProvider;
    /** The API key as typed. */
    draftKey: string;
    /** Changes the typed API key, or drops it for the stored one when null. */
    onDraftChange: (draft: string | null) => void;
    onUpdate: (patch: WebProviderPatch) => Promise<void>;
}

/**
 * One backend row inside the web backends settings section, composed over
 * `SettingsField`.
 */
export function WebProviderDetail({
    provider,
    draftKey,
    onDraftChange,
    onUpdate,
}: WebProviderDetailProps) {
    const { t } = useTranslation();
    const [pending, setPending] = useState<"save" | "clear" | "toggle" | null>(
        null,
    );
    const nameId = useId();
    const inputId = useId();
    const trimmedKey = draftKey.trim();
    const busy = pending !== null;
    const canSave = isUnsavedKey(draftKey, provider);
    const switchDisabled =
        busy ||
        (provider.kind !== "native" &&
            provider.apiKey === "" &&
            trimmedKey === "");
    const host = HOSTS[provider.kind];

    const runUpdate = async (
        action: "save" | "clear" | "toggle",
        patch: WebProviderPatch,
        storesKey: boolean,
    ) => {
        setPending(action);
        try {
            await onUpdate(patch);
            if (storesKey) {
                onDraftChange(null);
            }
        } catch (e) {
            showFailureToast(e, t);
        } finally {
            setPending(null);
        }
    };

    const toggle = (enabled: boolean) => {
        const includeDraft =
            enabled && provider.kind !== "native" && provider.apiKey === "";
        const patch: WebProviderPatch = includeDraft
            ? { apiKey: trimmedKey, enabled }
            : { enabled };
        void runUpdate("toggle", patch, includeDraft);
    };

    return (
        <fieldset
            aria-labelledby={nameId}
            data-slot="web-backend-row"
            className="flex flex-col"
        >
            <SettingsField
                align="top"
                label={
                    <span className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                        <span id={nameId}>{provider.name}</span>
                        <span className="text-caption font-normal text-muted-foreground">
                            {host === undefined ? (
                                t("provider.webCapFetchOnly")
                            ) : (
                                <>
                                    {t("provider.webCapBoth")}
                                    {" · "}
                                    <span className="font-mono">{host}</span>
                                </>
                            )}
                        </span>
                    </span>
                }
                description={
                    provider.kind === "native" ? (
                        <>
                            <span>{t("provider.webNativeDesc")}</span>
                            {" · "}
                            <span className="text-caption">
                                {t("provider.webLocalNoKey")}
                            </span>
                        </>
                    ) : undefined
                }
            >
                <Switch
                    checked={provider.enabled}
                    disabled={switchDisabled}
                    onCheckedChange={toggle}
                    aria-label={t("provider.enableWebProvider", {
                        name: provider.name,
                    })}
                />
            </SettingsField>
            {provider.kind !== "native" && (
                <div className="flex flex-wrap items-center gap-2 pb-3.5">
                    <div className="min-w-0 flex-1">
                        <PasswordInput
                            showLabel={t("passwordInput.show")}
                            hideLabel={t("passwordInput.hide")}
                            id={inputId}
                            aria-label={t("provider.apiKey")}
                            value={draftKey}
                            onChange={(event) =>
                                onDraftChange(event.target.value)
                            }
                            placeholder={t("provider.apiKeyPlaceholder")}
                            autoComplete="off"
                        />
                    </div>
                    <Button
                        type="button"
                        size="sm"
                        loading={pending === "save"}
                        disabled={busy || !canSave}
                        onClick={() =>
                            void runUpdate("save", { apiKey: trimmedKey }, true)
                        }
                    >
                        {t("common.save")}
                    </Button>
                    {provider.apiKey !== "" && (
                        <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            loading={pending === "clear"}
                            disabled={busy}
                            onClick={() =>
                                void runUpdate("clear", { apiKey: "" }, true)
                            }
                        >
                            {t("provider.clearKey")}
                        </Button>
                    )}
                </div>
            )}
        </fieldset>
    );
}
