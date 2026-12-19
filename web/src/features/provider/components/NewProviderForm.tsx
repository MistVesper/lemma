import { useId, useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { FieldViolation_Field } from "@/gen/lemma/v1/errors_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";
import { fieldViolationTexts, formFailureTexts } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { failureLinesNode } from "@/store/failure-lines-node";
import {
    Button,
    Input,
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
    SettingsField,
    SettingsPage,
    SettingsSectionCompact,
} from "@/ui";

import { API_FORMAT_I18N_KEYS, API_FORMATS, ApiFormat } from "../api-format";
import type { KnownApiFormat } from "../api-format";
import type { ConnectionValues } from "../connection";
import { ConnectionFields } from "./ConnectionFields";

export interface NewProviderData extends ConnectionValues {
    apiFormat: KnownApiFormat;
    identifier: string;
    name: string;
}

interface NewProviderFormProps {
    index?: ReactNode;
    onSave: (data: NewProviderData) => Promise<void>;
    onCancel: () => void;
}

const ON_SCREEN_FIELDS = [
    FieldViolation_Field.PROVIDER_IDENTIFIER,
    FieldViolation_Field.PROVIDER_BASE_URL,
] as const;

/** Blank custom provider page; saving creates the provider. */
export function NewProviderForm({
    index,
    onSave,
    onCancel,
}: NewProviderFormProps) {
    const { t } = useTranslation();
    const nameId = useId();
    const identifierId = useId();
    const formatId = useId();
    const [apiFormat, setApiFormat] = useState<KnownApiFormat>(
        ApiFormat.OPENAI,
    );
    const [identifier, setIdentifier] = useState("");
    const [name, setName] = useState("");
    const [connection, setConnection] = useState<ConnectionValues>({
        apiKey: "",
        baseUrl: "",
        apiPath: "",
        modelsPath: "",
    });
    const [busy, setBusy] = useState(false);
    const [failure, setFailure] = useState<Failure | undefined>(undefined);
    const title = name.trim() === "" ? identifier.trim() : name.trim();
    const formatItems = API_FORMATS.map((format) => ({
        value: format,
        label: t(API_FORMAT_I18N_KEYS[format]),
    }));

    const handleSave = async () => {
        const trimmedIdentifier = identifier.trim();
        setBusy(true);
        setFailure(undefined);
        try {
            await onSave({
                apiFormat,
                identifier: trimmedIdentifier,
                name: name.trim() === "" ? trimmedIdentifier : name.trim(),
                apiKey: connection.apiKey.trim(),
                baseUrl: connection.baseUrl.trim(),
                apiPath: connection.apiPath.trim(),
                modelsPath: connection.modelsPath.trim(),
            });
        } catch (e) {
            setFailure(toFailure(e));
        } finally {
            setBusy(false);
        }
    };

    const identifierLines =
        failure === undefined
            ? []
            : fieldViolationTexts(
                  failure,
                  FieldViolation_Field.PROVIDER_IDENTIFIER,
                  t,
              );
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
        <SettingsPage
            index={index}
            title={title === "" ? t("provider.newProvider") : title}
            badge={t("provider.newProviderHint")}
        >
            <SettingsSectionCompact
                error={failureLinesNode(failure, formLines, t)}
                footer={
                    <div className="flex items-center gap-2.5 pt-2">
                        <Button
                            type="button"
                            disabled={busy}
                            onClick={() => void handleSave()}
                        >
                            {t("provider.createAction")}
                        </Button>
                        <Button
                            type="button"
                            variant="outline"
                            disabled={busy}
                            onClick={onCancel}
                        >
                            {t("common.cancel")}
                        </Button>
                    </div>
                }
            >
                <SettingsField
                    label={t("provider.name")}
                    htmlFor={nameId}
                    description={t("provider.nameDesc")}
                >
                    <Input
                        id={nameId}
                        value={name}
                        onChange={(e) => setName(e.target.value)}
                        placeholder={t("provider.namePlaceholder")}
                    />
                </SettingsField>
                <SettingsField
                    label={t("provider.identifier")}
                    htmlFor={identifierId}
                    description={t("provider.identifierHint")}
                    error={failureLinesNode(failure, identifierLines, t)}
                >
                    <Input
                        id={identifierId}
                        value={identifier}
                        onChange={(e) => setIdentifier(e.target.value)}
                        placeholder={t("provider.identifierPlaceholder")}
                        aria-invalid={identifierLines.length > 0}
                    />
                </SettingsField>
                <SettingsField
                    label={t("provider.apiFormat")}
                    htmlFor={formatId}
                    description={t("provider.apiFormatDesc")}
                >
                    <Select
                        items={formatItems}
                        value={apiFormat}
                        onValueChange={(value) => {
                            for (const option of API_FORMATS.filter(
                                (format) => format === value,
                            )) {
                                setApiFormat(option);
                            }
                        }}
                    >
                        <SelectTrigger
                            id={formatId}
                            className="w-full"
                        >
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {formatItems.map(({ value, label }) => (
                                <SelectItem
                                    key={value}
                                    value={value}
                                >
                                    {label}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </SettingsField>
                <ConnectionFields
                    apiFormat={apiFormat}
                    values={connection}
                    apiKeyDescription={undefined}
                    baseUrlError={failureLinesNode(failure, baseUrlLines, t)}
                    onChange={setConnection}
                />
            </SettingsSectionCompact>
        </SettingsPage>
    );
}
