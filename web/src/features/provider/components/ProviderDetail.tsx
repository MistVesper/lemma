import { useId, useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { FieldViolation_Field } from "@/gen/lemma/v1/errors_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";
import type { ApiFormat } from "@/gen/lemma/v1/provider_pb";
import { fieldViolationTexts, formFailureTexts } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { failureLinesNode } from "@/store/failure-lines-node";
import { Input, SettingsField, SettingsSectionCompact } from "@/ui";

import { API_FORMAT_I18N_KEYS, knownApiFormat } from "../api-format";
import { connectionPatch } from "../connection";
import type { ConnectionValues } from "../connection";
import { ProviderSource } from "../store";
import type {
    CapabilityCatalogItem,
    Model,
    ParamCatalogItem,
    Provider,
    ProviderPatch,
} from "../store";
import { ConfirmButton } from "./ConfirmButton";
import { ConnectionCheck } from "./ConnectionCheck";
import { ConnectionFields } from "./ConnectionFields";
import { ModelList } from "./ModelList";
import { ProviderHeader } from "./ProviderHeader";
import { SaveBar } from "./SaveBar";

interface ProviderDetailProps {
    index: ReactNode;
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
    onCheck: (model: string) => Promise<string>;
    onReset: () => Promise<void>;
    onDelete: () => Promise<void>;
}

const ON_SCREEN_FIELDS = [FieldViolation_Field.PROVIDER_BASE_URL] as const;

/**
 * Settings canvas of one predefined or custom provider: connection fields,
 * model list, diagnostics, preset reset while modified, and custom deletion.
 */
export function ProviderDetail({
    index,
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
    const predefined = provider.source === ProviderSource.PREDEFINED;
    const formatKey = API_FORMAT_I18N_KEYS[knownApiFormat(provider.apiFormat)];
    const saved: ConnectionValues = {
        apiKey: provider.apiKey,
        baseUrl: provider.baseUrl,
        apiPath: provider.apiPath,
        modelsPath: provider.modelsPath,
    };
    const [draft, setDraft] = useState<ConnectionValues | null>(null);
    const [nameDraft, setNameDraft] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);
    const [failure, setFailure] = useState<Failure | undefined>(undefined);

    const values = draft ?? saved;
    const name = nameDraft ?? provider.name;
    const nextName = name.trim() === "" ? provider.identifier : name.trim();
    const connPatch = connectionPatch(values, saved);
    const patch: ProviderPatch =
        nextName === provider.name
            ? connPatch
            : { ...connPatch, name: nextName };
    const dirty = Object.keys(patch).length > 0;
    const missingKey = predefined && provider.apiKey === "";

    const discardDrafts = () => {
        setDraft(null);
        setNameDraft(null);
    };

    const run = async (action: () => Promise<void>) => {
        setFailure(undefined);
        try {
            await action();
            discardDrafts();
        } catch (e) {
            setFailure(toFailure(e));
        }
    };

    const save = async () => {
        setBusy(true);
        await run(() => onSave(patch));
        setBusy(false);
    };

    const baseUrlLines =
        failure === undefined
            ? []
            : fieldViolationTexts(
                  failure,
                  FieldViolation_Field.PROVIDER_BASE_URL,
                  t,
              );
    const formLines =
        failure === undefined
            ? []
            : formFailureTexts(failure, ON_SCREEN_FIELDS, t);

    return (
        <ProviderHeader
            index={index}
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
                    <ConfirmButton
                        label={t("provider.resetPreset")}
                        confirmLabel={t("provider.resetConfirmInline")}
                        onConfirm={() => void run(onReset)}
                    />
                )
            }
        >
            <SettingsSectionCompact
                error={failureLinesNode(failure, formLines, t)}
                footer={
                    dirty && (
                        <SaveBar
                            message={t("provider.unsavedChanges")}
                            busy={busy}
                            onSave={() => void save()}
                            onCancel={() => {
                                discardDrafts();
                                setFailure(undefined);
                            }}
                        />
                    )
                }
            >
                <SettingsField
                    label={t("provider.apiFormat")}
                    description={t("provider.apiFormatDesc")}
                >
                    <div className="text-small text-muted-foreground">
                        <span>{t(formatKey)}</span>
                        <span className="mx-2 text-subtle-foreground">·</span>
                        <span>
                            ID{" "}
                            <code className="font-mono text-small text-foreground">
                                {provider.identifier}
                            </code>
                        </span>
                    </div>
                </SettingsField>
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
                    apiFormat={provider.apiFormat}
                    values={values}
                    apiKeyDescription={
                        missingKey ? t("provider.enableNeedsKey") : undefined
                    }
                    baseUrlError={failureLinesNode(failure, baseUrlLines, t)}
                    onChange={setDraft}
                />
            </SettingsSectionCompact>
            <ModelList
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
            <SettingsSectionCompact title={t("provider.diagnostics")}>
                <ConnectionCheck
                    models={provider.models.map((model) => model.id)}
                    target={{
                        apiKey: values.apiKey,
                        baseUrl: values.baseUrl,
                        apiPath: values.apiPath,
                        apiFormat: provider.apiFormat,
                    }}
                    disabled={dirty || missingKey}
                    onCheck={onCheck}
                />
            </SettingsSectionCompact>
            {!predefined && (
                <div className="mt-5 border-t border-border pt-3">
                    <ConfirmButton
                        label={t("provider.deleteProvider")}
                        confirmLabel={t("provider.deleteConfirmInline")}
                        onConfirm={() => void run(onDelete)}
                    />
                </div>
            )}
        </ProviderHeader>
    );
}
