import { useId, useState } from "react";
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
    ProviderEndpoint,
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
    /** The edits of the provider with the endpoint `endpointId` open. */
    editsOf: (endpointId: string) => ProviderEdits;
    drafts: StoreApi<ProviderDrafts>;
    onNewModels: (
        apiFormat: ApiFormat,
        baseUrl: string,
        ids: string[],
    ) => Promise<Model[]>;
    onFetchModels: (endpointId: string) => Promise<string[]>;
    onCheck: (endpointId: string, model: string) => Promise<void>;
}

/**
 * Settings canvas of one built-in or custom provider, opening on its first
 * enabled endpoint, or on its first one while none is enabled.
 */
export function ProviderDetail({
    provider,
    ...page
}: ProviderDetailProps): ReactNode {
    const { endpoints } = provider;
    const [selected, setSelected] = useState(
        () => endpoints.find(({ enabled }) => enabled)?.apiFormat,
    );
    const endpoint =
        endpoints.find(({ apiFormat }) => apiFormat === selected) ??
        endpoints.at(0);
    return (
        endpoint !== undefined && (
            <EndpointPage
                {...page}
                provider={provider}
                endpoint={endpoint}
                onSelectFormat={setSelected}
            />
        )
    );
}

const ON_SCREEN_FIELDS = ["provider_base_url"] as const;

interface EndpointPageProps extends ProviderDetailProps {
    endpoint: ProviderEndpoint;
    onSelectFormat: (apiFormat: ApiFormat) => void;
}

/**
 * The name of a provider with one of its endpoints: API format, connection
 * fields, model list, and connectivity check, beside the reset of a built-in
 * provider while it has changes and the deletion of a custom one. The name and
 * the connection are saved once the focus leaves them, and before any other
 * change or request that depends on them.
 */
function EndpointPage({
    renderIndex,
    provider,
    endpoint,
    capabilityCatalog,
    paramCatalog,
    editsOf,
    drafts,
    onSelectFormat,
    onNewModels,
    onFetchModels,
    onCheck,
}: EndpointPageProps) {
    const { t } = useTranslation();
    const nameId = useId();
    const edits = editsOf(endpoint.id);
    const { name, connection, failure, modelsFailure } = useStore(drafts);
    const { guardLeave, guard } = useUnsavedGuard(edits);
    const values = { ...connectionOf(endpoint), ...connection };
    const missingKey = provider.builtin && values.apiKey.trim() === "";

    const baseUrlError =
        failure === undefined
            ? undefined
            : failureLinesNode(
                  failure,
                  fieldViolationTexts(failure, "provider_base_url", t),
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
        const { apiFormat, baseUrl } = storedEndpoint(endpoint);
        return onNewModels(apiFormat, baseUrl, ids);
    };

    const selectFormat = async (apiFormat: ApiFormat) => {
        if (await edits.leaveEndpoint()) {
            onSelectFormat(apiFormat);
        }
    };

    return (
        <ProviderHeader
            index={renderIndex(guardLeave)}
            name={provider.name}
            enabled={endpoint.enabled}
            toggleDisabled={!endpoint.enabled && missingKey}
            onToggleEnabled={(enabled) => void edits.setEnabled(enabled)}
            resetAction={
                provider.resettable && (
                    <ConfirmedAction
                        label={t("provider.resetPreset")}
                        title={t("provider.resetTitle")}
                        description={t("provider.resetDescription")}
                        tone="destructive"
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
                    apiFormat={endpoint.apiFormat}
                    onChange={(apiFormat) => void selectFormat(apiFormat)}
                />
                <CommitUnit onCommit={edits.commitName}>
                    <SettingsField
                        label={t("provider.name")}
                        htmlFor={nameId}
                    >
                        <Input
                            id={nameId}
                            value={name ?? provider.name}
                            onChange={(e) =>
                                drafts.setState({ name: e.target.value })
                            }
                            placeholder={provider.id}
                        />
                    </SettingsField>
                </CommitUnit>
                <CommitUnit onCommit={edits.commitConnection}>
                    <ConnectionFields
                        key={endpoint.apiFormat}
                        apiFormat={endpoint.apiFormat}
                        values={values}
                        apiKeyDescription={
                            missingKey
                                ? t("provider.enableNeedsKey")
                                : undefined
                        }
                        baseUrlError={baseUrlError}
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
                key={endpoint.apiFormat}
                apiFormat={endpoint.apiFormat}
                models={endpoint.models}
                capabilityCatalog={capabilityCatalog}
                paramCatalog={paramCatalog}
                saveFailure={modelsFailure}
                onNewModels={buildModels}
                onChange={edits.changeModels}
                onFetch={async () =>
                    (await edits.storeDrafts())
                        ? onFetchModels(endpoint.id)
                        : null
                }
            />
            <SettingsSection layout="stacked">
                <ConnectionCheck
                    key={endpoint.apiFormat}
                    models={endpoint.models.map((model) => model.id)}
                    target={values}
                    disabled={missingKey}
                    onPrepare={async () =>
                        (await edits.storeDrafts())
                            ? connectionOf(storedEndpoint(endpoint))
                            : null
                    }
                    onCheck={(model) => onCheck(endpoint.id, model)}
                />
            </SettingsSection>
            {!provider.builtin && (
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
            <UnsavedChangesGuard {...guard} />
        </ProviderHeader>
    );
}

/** `endpoint` as its latest save left it, which a render may not show yet. */
function storedEndpoint(endpoint: ProviderEndpoint): ProviderEndpoint {
    return (
        useProviderStore
            .getState()
            .list.flatMap(({ endpoints }) => endpoints)
            .find(({ id }) => id === endpoint.id) ?? endpoint
    );
}
