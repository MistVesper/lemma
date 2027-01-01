import { useTranslation } from "react-i18next";
import { useStore } from "zustand";
import type { StoreApi } from "zustand";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { CapabilityCatalogItem } from "@/gen/wire/CapabilityCatalogItem";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import type { ProviderEndpoint } from "@/gen/wire/ProviderEndpoint";
import { fieldViolationTexts, formFailureTexts } from "@/i18n/failure-text";
import { failureLinesNode } from "@/store/failure-lines-node";
import { readyValue } from "@/store/loaded-hook";
import { CommitUnit } from "@/ui/composites/CommitUnit";
import { SettingsSection } from "@/ui/composites/SettingsSection";

import { clearFieldViolations } from "../clear-field-violations";
import { changedFields, connectionOf } from "../connection";
import { changeEndpointDrafts, endpointDrafts } from "../provider-drafts";
import type { ProviderDrafts } from "../provider-drafts";
import type { ProviderEdits } from "../provider-edits";
import { useProviderStore } from "../store";
import { ConnectionCheck } from "./ConnectionCheck";
import { ConnectionFields } from "./ConnectionFields";
import { EndpointStrip } from "./EndpointStrip";
import { ModelList } from "./ModelList";

const ON_SCREEN_FIELDS = ["provider_base_url"] as const;

/** What the settings of an endpoint load and ask of the engine. */
export interface EndpointRequests {
    capabilityCatalog: readonly CapabilityCatalogItem[];
    paramCatalog: readonly ParamCatalogItem[];
    onNewModels: (
        apiFormat: ApiFormat,
        baseUrl: string,
        ids: string[],
    ) => Promise<Model[]>;
    onFetchModels: (endpointId: string) => Promise<string[]>;
    onCheck: (endpointId: string, model: string) => Promise<void>;
}

interface EndpointSettingsProps extends EndpointRequests {
    endpoint: ProviderEndpoint;
    /** Whether the endpoint works only with an API key. */
    keyRequired: boolean;
    edits: ProviderEdits;
    drafts: StoreApi<ProviderDrafts>;
    /** Absent on an endpoint its provider keeps. */
    onRemove: (() => void) | undefined;
}

/**
 * Status, connection fields, model list, and connectivity check of the open
 * endpoint. The connection is saved once the focus leaves its fields, and
 * before any other change or request that depends on it.
 */
export function EndpointSettings({
    endpoint,
    keyRequired,
    edits,
    drafts,
    onRemove,
    capabilityCatalog,
    paramCatalog,
    onNewModels,
    onFetchModels,
    onCheck,
}: EndpointSettingsProps) {
    const { t } = useTranslation();
    const { connection, failure, modelsFailure } = useStore(drafts, (state) =>
        endpointDrafts(state, endpoint.id),
    );
    const values = { ...connectionOf(endpoint), ...connection };
    const missingKey = keyRequired && values.apiKey.trim() === "";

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

    return (
        <>
            <SettingsSection
                layout="stacked"
                error={failureLinesNode(failure, formLines, t)}
            >
                <div className="pb-2">
                    <EndpointStrip
                        endpoint={endpoint}
                        toggleDisabled={!endpoint.enabled && missingKey}
                        onToggleEnabled={(enabled) =>
                            void edits.setEnabled(enabled)
                        }
                        onRemove={onRemove}
                    />
                </div>
                <CommitUnit onCommit={edits.commitConnection}>
                    <ConnectionFields
                        apiFormat={endpoint.apiFormat}
                        values={values}
                        apiKeyDescription={
                            missingKey
                                ? t("provider.enableNeedsKey")
                                : undefined
                        }
                        baseUrlError={baseUrlError}
                        onChange={(typed) =>
                            changeEndpointDrafts(
                                drafts,
                                endpoint.id,
                                (current) => ({
                                    connection: {
                                        ...current.connection,
                                        ...changedFields(typed, values),
                                    },
                                    failure:
                                        typed.baseUrl === values.baseUrl
                                            ? current.failure
                                            : clearFieldViolations(
                                                  current.failure,
                                                  "provider_base_url",
                                              ),
                                }),
                            )
                        }
                    />
                </CommitUnit>
            </SettingsSection>
            <ModelList
                apiFormat={endpoint.apiFormat}
                baseUrl={endpoint.baseUrl}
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
        </>
    );
}

/** `endpoint` as its latest save left it, which a render may not show yet. */
function storedEndpoint(endpoint: ProviderEndpoint): ProviderEndpoint {
    return (
        readyValue(useProviderStore.getState().data)
            ?.list.flatMap(({ endpoints }) => endpoints)
            .find(({ id }) => id === endpoint.id) ?? endpoint
    );
}
