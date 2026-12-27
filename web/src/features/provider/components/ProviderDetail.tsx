import { useId, useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { ApiFormat } from "@/gen/wire/ApiFormat";
import { fieldViolationTexts, formFailureTexts } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { failureLinesNode } from "@/store/failure-lines-node";
import {
    Input,
    SaveBar,
    SettingsField,
    SettingsSection,
    UnsavedChangesGuard,
    useUnsavedGuard,
} from "@/ui";
import type { GuardLeave } from "@/ui";

import { clearFieldViolations } from "../clear-field-violations";
import { connectionPatch } from "../connection";
import type { ConnectionValues } from "../connection";
import type {
    CapabilityCatalogItem,
    Model,
    ParamCatalogItem,
    Provider,
    ProviderPatch,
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
    onNewModels: (
        apiFormat: ApiFormat,
        baseUrl: string,
        ids: string[],
    ) => Promise<Model[]>;
    onSave: (patch: ProviderPatch) => Promise<void>;
    onToggleEnabled: (enabled: boolean) => void;
    onModelsChange: (models: Model[]) => Promise<void>;
    onFetchModels: () => Promise<string[]>;
    onCheck: (model: string) => Promise<void>;
    onReset: () => Promise<void>;
    onDelete: () => Promise<void>;
}

/** Unsaved endpoint settings of the API format they were typed for. */
interface EndpointDraft {
    apiFormat: ApiFormat;
    values: Pick<ConnectionValues, "baseUrl" | "apiPath" | "modelsPath">;
}

const ON_SCREEN_FIELDS = ["provider_api_format", "provider_base_url"] as const;

/**
 * Settings canvas of one predefined or custom provider: API format, connection
 * fields, model list, diagnostics, preset reset while modified, and custom
 * deletion. Switching the format applies at once and discards unsaved endpoint
 * edits, because each format has its own endpoint and models; edits of the name
 * and the API key, which the formats share, stay.
 */
export function ProviderDetail({
    renderIndex,
    provider,
    capabilityCatalog,
    paramCatalog,
    onNewModels,
    onSave,
    onToggleEnabled,
    onModelsChange,
    onFetchModels,
    onCheck,
    onReset,
    onDelete,
}: ProviderDetailProps) {
    const { t } = useTranslation();
    const nameId = useId();
    const predefined = provider.source === "predefined";
    const saved: ConnectionValues = {
        apiKey: provider.apiKey,
        baseUrl: provider.baseUrl,
        apiPath: provider.apiPath,
        modelsPath: provider.modelsPath,
    };
    const [apiKeyDraft, setApiKeyDraft] = useState<string | null>(null);
    const [endpointDraft, setEndpointDraft] = useState<EndpointDraft | null>(
        null,
    );
    const [nameDraft, setNameDraft] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);
    const [failure, setFailure] = useState<ClientFailure | undefined>(
        undefined,
    );

    const values: ConnectionValues = {
        ...saved,
        ...(endpointDraft?.apiFormat === provider.apiFormat
            ? endpointDraft.values
            : {}),
        apiKey: apiKeyDraft ?? provider.apiKey,
    };
    const name = nameDraft ?? provider.name;
    const nextName = name.trim() === "" ? provider.identifier : name.trim();
    const connPatch = connectionPatch(values, saved);
    const patch: ProviderPatch =
        nextName === provider.name
            ? connPatch
            : { ...connPatch, name: nextName };
    const dirty = Object.keys(patch).length > 0;
    const missingKey = predefined && provider.apiKey === "";
    const { guardLeave, guard } = useUnsavedGuard(dirty);

    const discardDrafts = () => {
        setApiKeyDraft(null);
        setEndpointDraft(null);
        setNameDraft(null);
    };

    const run = async (action: () => Promise<void>, onSuccess: () => void) => {
        setFailure(undefined);
        try {
            await action();
            onSuccess();
        } catch (e) {
            setFailure(toFailure(e));
        }
    };

    const save = async (changes: ProviderPatch, onSuccess: () => void) => {
        setBusy(true);
        await run(() => onSave(changes), onSuccess);
        setBusy(false);
    };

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
            toggleDisabled={
                !provider.enabled && (missingKey || (predefined && dirty))
            }
            onToggleEnabled={onToggleEnabled}
            resetAction={
                provider.presetModified && (
                    <ConfirmedAction
                        label={t("provider.resetPreset")}
                        title={t("provider.resetTitle")}
                        description={t("provider.resetDescription")}
                        tone="default"
                        onConfirm={() => void run(onReset, discardDrafts)}
                    />
                )
            }
        >
            <SettingsSection
                layout="stacked"
                error={failureLinesNode(failure, formLines, t)}
                footer={
                    dirty && (
                        <SaveBar
                            message={t("provider.unsavedChanges")}
                            saveLabel={t("common.save")}
                            cancelLabel={t("common.cancel")}
                            busy={busy}
                            onSave={() => void save(patch, discardDrafts)}
                            onCancel={() => {
                                discardDrafts();
                                setFailure(undefined);
                            }}
                        />
                    )
                }
            >
                <ProviderFormatField
                    provider={provider}
                    error={fieldError("provider_api_format")}
                    onChange={(apiFormat) =>
                        void save({ apiFormat }, () => setEndpointDraft(null))
                    }
                />
                <SettingsField
                    label={t("provider.name")}
                    htmlFor={nameId}
                    description={t("provider.nameDesc")}
                >
                    <Input
                        id={nameId}
                        value={name}
                        onChange={(e) => setNameDraft(e.target.value)}
                        placeholder={provider.identifier}
                    />
                </SettingsField>
                <ConnectionFields
                    key={provider.apiFormat}
                    apiFormat={provider.apiFormat}
                    values={values}
                    apiKeyDescription={
                        missingKey ? t("provider.enableNeedsKey") : undefined
                    }
                    baseUrlError={fieldError("provider_base_url")}
                    onChange={({ apiKey, ...endpoint }) => {
                        setApiKeyDraft(apiKey);
                        setEndpointDraft({
                            apiFormat: provider.apiFormat,
                            values: endpoint,
                        });
                        if (endpoint.baseUrl !== values.baseUrl) {
                            setFailure(
                                clearFieldViolations(
                                    failure,
                                    "provider_base_url",
                                ),
                            );
                        }
                    }}
                />
            </SettingsSection>
            <ModelList
                key={provider.apiFormat}
                apiFormat={provider.apiFormat}
                models={provider.models}
                capabilityCatalog={capabilityCatalog}
                paramCatalog={paramCatalog}
                onNewModels={(ids) =>
                    onNewModels(provider.apiFormat, values.baseUrl, ids)
                }
                fetchDisabled={dirty}
                onChange={onModelsChange}
                onFetch={onFetchModels}
            />
            <SettingsSection
                layout="stacked"
                title={t("provider.diagnostics")}
            >
                <ConnectionCheck
                    key={provider.apiFormat}
                    models={provider.models.map((model) => model.id)}
                    target={{
                        apiKey: values.apiKey,
                        baseUrl: values.baseUrl,
                        apiPath: values.apiPath,
                    }}
                    disabled={dirty || missingKey}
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
                        onConfirm={() => void run(onDelete, discardDrafts)}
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
