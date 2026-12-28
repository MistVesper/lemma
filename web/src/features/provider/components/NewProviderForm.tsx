import { useId, useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { ApiFormat } from "@/gen/wire/ApiFormat";
import { fieldViolationTexts, formFailureTexts } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { failureLinesNode } from "@/store/failure-lines-node";
import {
    Button,
    Input,
    SettingsField,
    SettingsPage,
    SettingsSection,
    UnsavedChangesGuard,
    useUnsavedGuard,
} from "@/ui";
import type { GuardLeave } from "@/ui";

import { API_FORMATS } from "../api-format";
import { clearFieldViolations } from "../clear-field-violations";
import type { ConnectionValues } from "../connection";
import type { NewProvider } from "../store";
import { ApiFormatSelect } from "./ApiFormatSelect";
import { ConnectionFields } from "./ConnectionFields";

interface NewProviderFormProps {
    /** Draws the directory, whose controls leave this page by `guardLeave`. */
    renderIndex: (guardLeave: GuardLeave) => ReactNode;
    onSave: (data: NewProvider) => Promise<void>;
    onCancel: () => void;
}

const ON_SCREEN_FIELDS = ["provider_identifier", "provider_base_url"] as const;

/** Blank custom provider page; saving creates the provider. */
export function NewProviderForm({
    renderIndex,
    onSave,
    onCancel,
}: NewProviderFormProps) {
    const { t } = useTranslation();
    const nameId = useId();
    const identifierId = useId();
    const formatId = useId();
    const [apiFormat, setApiFormat] = useState<ApiFormat>(
        "openai-chat-completions",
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
    const [failure, setFailure] = useState<ClientFailure | undefined>(
        undefined,
    );
    const title = name.trim() === "" ? identifier.trim() : name.trim();
    const filled = [
        identifier,
        name,
        connection.apiKey,
        connection.baseUrl,
        connection.apiPath,
        connection.modelsPath,
    ].some((value) => value.trim() !== "");
    const { guardLeave, guard } = useUnsavedGuard({
        exist: () => filled,
        save: () => Promise.resolve(false),
        discard: () => {},
    });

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
            : fieldViolationTexts(failure, "provider_identifier", t);
    const baseUrlLines =
        failure === undefined
            ? []
            : fieldViolationTexts(failure, "provider_base_url", t);
    const formLines =
        failure === undefined
            ? []
            : formFailureTexts(failure, ON_SCREEN_FIELDS, t);

    return (
        <SettingsPage
            index={renderIndex(guardLeave)}
            title={title === "" ? t("provider.newProvider") : title}
            badge={t("provider.newProviderHint")}
        >
            <SettingsSection
                layout="stacked"
                error={failureLinesNode(failure, formLines, t)}
                footer={
                    <div className="flex items-center gap-2">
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
                        onChange={(e) => {
                            setIdentifier(e.target.value);
                            setFailure(
                                clearFieldViolations(
                                    failure,
                                    "provider_identifier",
                                ),
                            );
                        }}
                        placeholder={t("provider.identifierPlaceholder")}
                        aria-invalid={identifierLines.length > 0}
                    />
                </SettingsField>
                <SettingsField
                    label={t("provider.apiFormat")}
                    htmlFor={formatId}
                    description={t("provider.apiFormatDesc")}
                >
                    <ApiFormatSelect
                        id={formatId}
                        formats={API_FORMATS}
                        value={apiFormat}
                        onChange={setApiFormat}
                    />
                </SettingsField>
                <ConnectionFields
                    apiFormat={apiFormat}
                    values={connection}
                    apiKeyDescription={undefined}
                    baseUrlError={failureLinesNode(failure, baseUrlLines, t)}
                    onChange={(edited) => {
                        setConnection(edited);
                        if (edited.baseUrl !== connection.baseUrl) {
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
            <UnsavedChangesGuard
                {...guard}
                description={t("provider.discardDesc")}
            />
        </SettingsPage>
    );
}
