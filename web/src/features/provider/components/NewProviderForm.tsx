import { useEffect, useId, useRef, useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { ApiFormat } from "@/gen/wire/ApiFormat";
import { fieldViolationTexts, formFailureTexts } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { failureLinesNode } from "@/store/failure-lines-node";
import { SettingsField } from "@/ui/composites/SettingsField";
import { SettingsPage } from "@/ui/composites/SettingsPage";
import { SettingsSection } from "@/ui/composites/SettingsSection";
import { UnsavedChangesGuard } from "@/ui/composites/UnsavedChangesGuard";
import { useUnsavedGuard } from "@/ui/hooks/useUnsavedGuard";
import type { GuardLeave } from "@/ui/hooks/useUnsavedGuard";
import { Button } from "@/ui/primitives/button";
import { Input } from "@/ui/primitives/input";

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

type FormStatus =
    | { case: "editing"; failure: ClientFailure | undefined }
    | { case: "saving" };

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
    });
    const [status, setStatus] = useState<FormStatus>({
        case: "editing",
        failure: undefined,
    });
    const mounted = useRef(false);
    useEffect(() => {
        mounted.current = true;
        return () => {
            mounted.current = false;
        };
    }, []);
    const saving = status.case === "saving";
    const failure = status.case === "editing" ? status.failure : undefined;
    const title = name.trim() === "" ? identifier.trim() : name.trim();
    const filled = [
        identifier,
        name,
        connection.apiKey,
        connection.baseUrl,
        connection.apiPath,
    ].some((value) => value.trim() !== "");
    const { guardLeave, guard } = useUnsavedGuard({
        exist: () => filled,
        save: () => Promise.resolve(false),
        discard: () => {},
    });

    const clearViolations = (field: (typeof ON_SCREEN_FIELDS)[number]) =>
        setStatus((current) =>
            current.case === "editing"
                ? {
                      case: "editing",
                      failure: clearFieldViolations(current.failure, field),
                  }
                : current,
        );

    const handleSave = async () => {
        if (status.case === "saving") {
            return;
        }
        const trimmedIdentifier = identifier.trim();
        setStatus({ case: "saving" });
        let refused: ClientFailure | undefined;
        try {
            await onSave({
                apiFormat,
                id: trimmedIdentifier,
                name: name.trim() === "" ? trimmedIdentifier : name.trim(),
                apiKey: connection.apiKey.trim(),
                baseUrl: connection.baseUrl.trim(),
                apiPath: connection.apiPath.trim(),
            });
        } catch (e) {
            refused = toFailure(e);
        }
        if (mounted.current) {
            setStatus({ case: "editing", failure: refused });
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
        >
            <SettingsSection
                layout="stacked"
                error={failureLinesNode(failure, formLines, t)}
                footer={
                    <div className="flex items-center gap-2">
                        <Button
                            type="button"
                            loading={saving}
                            onClick={() => void handleSave()}
                        >
                            {t("provider.createAction")}
                        </Button>
                        <Button
                            type="button"
                            variant="outline"
                            disabled={saving}
                            onClick={onCancel}
                        >
                            {t("common.cancel")}
                        </Button>
                    </div>
                }
            >
                <SettingsField
                    label={t("provider.identifier")}
                    htmlFor={identifierId}
                    description={t("provider.identifierDesc")}
                    error={failureLinesNode(failure, identifierLines, t)}
                >
                    <Input
                        id={identifierId}
                        value={identifier}
                        onChange={(e) => {
                            setIdentifier(e.target.value);
                            clearViolations("provider_identifier");
                        }}
                        placeholder={t("provider.identifierPlaceholder")}
                        aria-invalid={identifierLines.length > 0}
                    />
                </SettingsField>
                <SettingsField
                    label={t("provider.name")}
                    htmlFor={nameId}
                >
                    <Input
                        id={nameId}
                        value={name}
                        onChange={(e) => setName(e.target.value)}
                        placeholder={
                            identifier.trim() === ""
                                ? t("provider.identifierPlaceholder")
                                : identifier.trim()
                        }
                    />
                </SettingsField>
                <SettingsField
                    label={t("provider.apiFormat")}
                    htmlFor={formatId}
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
                            clearViolations("provider_base_url");
                        }
                    }}
                />
            </SettingsSection>
            <UnsavedChangesGuard {...guard} />
        </SettingsPage>
    );
}
