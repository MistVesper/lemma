import { useId } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useStore } from "zustand";
import type { StoreApi } from "zustand";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import { fieldViolationTexts, formFailureTexts } from "@/i18n/failure-text";
import { failureLinesNode } from "@/store/failure-lines-node";
import {
    CommitUnit,
    Input,
    SettingsField,
    SettingsSection,
    UnsavedChangesGuard,
    useUnsavedGuard,
} from "@/ui";
import type { GuardLeave } from "@/ui";

import { clearFieldViolations } from "../clear-field-violations";
import { changedFields, connectionOf } from "../connection";
import type { ProviderDrafts, ProviderEdits } from "../provider-edits";
import { useProviderStore } from "../store";
import type {
    CapabilityCatalogItem,
    Model,
    ParamCatalogItem,
    Provider,
} from "../store";
import { ConfirmedAction } from "./ConfirmedAction";
import { ConnectionCheck } from "./ConnectionCheck";
import { ConnectionFields } from "./ConnectionFields";
import { ModelList } from "./ModelList";
import { ProviderFormatField } from "./ProviderFormatField";
import { ProviderHeader } from "./ProviderHeader";

interface ProviderDetailProps {
    /** Draws the directory, whose controls leave this page by `guardLeave`. */
    renderIndex: (guardLeave: GuardLeave) => ReactNode;
    provider: Provider;
    capabilityCatalog: readonly CapabilityCatalogItem[];
    paramCatalog: readonly ParamCatalogItem[];
    edits: ProviderEdits;
    drafts: StoreApi<ProviderDrafts>;
    onNewModels: (
        apiFormat: ApiFormat,
        baseUrl: string,
        ids: string[],
    ) => Promise<Model[]>;
    onFetchModels: () => Promise<string[]>;
    onCheck: (model: string) => Promise<void>;
}

const ON_SCREEN_FIELDS = ["provider_api_format", "provider_base_url"] as const;

/**
 * Settings canvas of one predefined or custom provider: API format, connection
 * fields, model list, diagnostics, preset reset while modified, and custom
 * deletion. The name and the connection are saved once the focus leaves them,
 * and before any other change or request that depends on them.
 */
export function ProviderDetail({
    renderIndex,
    provider,
    capabilityCatalog,
    paramCatalog,
    edits,
    drafts,
    onNewModels,
    onFetchModels,
    onCheck,
}: ProviderDetailProps) {
    const { t } = useTranslation();
    const nameId = useId();
    const { name, connection, failure, modelsFailure } = useStore(drafts);
    const { guardLeave, guard } = useUnsavedGuard(edits);
    const predefined = provider.source === "predefined";
    const values = { ...connectionOf(provider), ...connection };
    const missingKey = predefined && values.apiKey.trim() === "";

    const fieldError = (field: (typeof ON_SCREEN_FIELDS)[number]) =>
        failure === undefined
            ? undefined
            : failureLinesNode(
                  failure,
                  fieldViolationTexts(failure, field, t),
                  t,
              );
    const formLines =
        failure === undefined
            ? []
            : formFailureTexts(failure, ON_SCREEN_FIELDS, t);

    const buildModels = async (ids: string[]) => {
        if (!(await edits.storeDrafts())) {
            return null;
        }
        const { apiFormat, baseUrl } = storedProvider(provider);
        return onNewModels(apiFormat, baseUrl, ids);
    };

    return (
        <ProviderHeader
            index={renderIndex(guardLeave)}
            name={provider.name}
            badge={
                predefined
                    ? t("provider.predefinedBadge")
                    : t("provider.customBadge")
            }
            enabled={provider.enabled}
            toggleDisabled={!provider.enabled && missingKey}
            onToggleEnabled={(enabled) => void edits.setEnabled(enabled)}
            resetAction={
                provider.presetModified && (
                    <ConfirmedAction
                        label={t("provider.resetPreset")}
                        title={t("provider.resetTitle")}
                        description={t("provider.resetDescription")}
                        tone="default"
                        onConfirm={edits.reset}
                    />
                )
            }
        >
            <SettingsSection
                layout="stacked"
                error={failureLinesNode(failure, formLines, t)}
            >
                <ProviderFormatField
                    provider={provider}
                    error={fieldError("provider_api_format")}
                    onChange={(apiFormat) => void edits.switchFormat(apiFormat)}
                />
                <CommitUnit onCommit={edits.commitName}>
                    <SettingsField
                        label={t("provider.name")}
                        htmlFor={nameId}
                        description={t("provider.nameDesc")}
                    >
                        <Input
                            id={nameId}
                            value={name ?? provider.name}
                            onChange={(e) =>
                                drafts.setState({ name: e.target.value })
                            }
                            placeholder={provider.identifier}
                        />
                    </SettingsField>
                </CommitUnit>
                <CommitUnit onCommit={edits.commitConnection}>
                    <ConnectionFields
                        key={provider.apiFormat}
                        apiFormat={provider.apiFormat}
                        values={values}
                        apiKeyDescription={
                            missingKey
                                ? t("provider.enableNeedsKey")
                                : undefined
                        }
                        baseUrlError={fieldError("provider_base_url")}
                        onChange={(typed) =>
                            drafts.setState({
                                connection: {
                                    ...connection,
                                    ...changedFields(typed, values),
                                },
                                failure:
                                    typed.baseUrl === values.baseUrl
                                        ? failure
                                        : clearFieldViolations(
                                              failure,
                                              "provider_base_url",
                                          ),
                            })
                        }
                    />
                </CommitUnit>
            </SettingsSection>
            <ModelList
                key={provider.apiFormat}
                apiFormat={provider.apiFormat}
                models={provider.models}
                capabilityCatalog={capabilityCatalog}
                paramCatalog={paramCatalog}
                saveFailure={modelsFailure}
                onNewModels={buildModels}
                onChange={edits.changeModels}
                onFetch={async () =>
                    (await edits.storeDrafts()) ? onFetchModels() : null
                }
            />
            <SettingsSection
                layout="stacked"
                title={t("provider.diagnostics")}
            >
                <ConnectionCheck
                    key={provider.apiFormat}
                    models={provider.models.map((model) => model.id)}
                    target={values}
                    disabled={missingKey}
                    onPrepare={async () =>
                        (await edits.storeDrafts())
                            ? connectionOf(storedProvider(provider))
                            : null
                    }
                    onCheck={onCheck}
                />
            </SettingsSection>
            {!predefined && (
                <div className="flex">
                    <ConfirmedAction
                        label={t("provider.deleteProvider")}
                        title={t("provider.deleteTitle")}
                        description={t("provider.deleteDescription")}
                        tone="destructive"
                        onConfirm={edits.remove}
                    />
                </div>
            )}
            <UnsavedChangesGuard
                {...guard}
                description={t("provider.discardDesc")}
            />
        </ProviderHeader>
    );
}

/** `provider` as its latest save left it, which a render may not show yet. */
function storedProvider(provider: Provider): Provider {
    return (
        useProviderStore
            .getState()
            .list.find((item) => item.id === provider.id) ?? provider
    );
}
