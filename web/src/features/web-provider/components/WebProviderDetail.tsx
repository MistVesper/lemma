import { useId } from "react";
import { useTranslation } from "react-i18next";

import type { WebProviderKind } from "@/gen/wire/WebProviderKind";
import { CommitUnit, PasswordInput, SettingsField, Switch } from "@/ui";

import type { WebProvider } from "../store";

const HOSTS: Partial<Record<WebProviderKind, string>> = {
    exa: "api.exa.ai",
    deepSeek: "api.deepseek.com",
};

interface WebProviderDetailProps {
    provider: WebProvider;
    /** The API key as typed. */
    draftKey: string;
    onDraftChange: (draft: string) => void;
    /** Saves the typed API key; an empty one turns the backend off. */
    onCommitKey: () => void;
    onToggle: (enabled: boolean) => void;
}

/**
 * One backend row inside the web backends settings section, composed over
 * `SettingsField`.
 */
export function WebProviderDetail({
    provider,
    draftKey,
    onDraftChange,
    onCommitKey,
    onToggle,
}: WebProviderDetailProps) {
    const { t } = useTranslation();
    const nameId = useId();
    const inputId = useId();
    const missingKey = provider.kind !== "native" && draftKey.trim() === "";
    const host = HOSTS[provider.kind];

    return (
        <fieldset
            aria-labelledby={nameId}
            data-slot="web-backend-row"
            className="flex flex-col"
        >
            <SettingsField
                align="top"
                label={
                    <span className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
                        <span id={nameId}>{provider.name}</span>
                        <span className="text-caption font-normal text-text-secondary">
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
                    disabled={!provider.enabled && missingKey}
                    onCheckedChange={onToggle}
                    aria-label={t("provider.enableWebProvider", {
                        name: provider.name,
                    })}
                />
            </SettingsField>
            {provider.kind !== "native" && (
                <div className="pb-3.5">
                    <CommitUnit onCommit={onCommitKey}>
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
                    </CommitUnit>
                </div>
            )}
        </fieldset>
    );
}
