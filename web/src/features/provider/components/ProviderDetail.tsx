import { useId, useState } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useStore } from "zustand";
import type { StoreApi } from "zustand";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { Provider } from "@/gen/wire/Provider";
import type { ProviderEndpoint } from "@/gen/wire/ProviderEndpoint";
import { CommitUnit } from "@/ui/composites/CommitUnit";
import { ConfirmDialog } from "@/ui/composites/ConfirmDialog";
import { ContentDissolve } from "@/ui/composites/ContentDissolve";
import { SettingsField } from "@/ui/composites/SettingsField";
import { SettingsPage } from "@/ui/composites/SettingsPage";
import { SettingsSection } from "@/ui/composites/SettingsSection";
import { UnsavedChangesGuard } from "@/ui/composites/UnsavedChangesGuard";
import { useUnsavedGuard } from "@/ui/hooks/useUnsavedGuard";
import type { GuardLeave } from "@/ui/hooks/useUnsavedGuard";
import { Badge } from "@/ui/primitives/badge";
import { Input } from "@/ui/primitives/input";

import { API_FORMAT_I18N_KEYS } from "../api-format";
import { openEndpoint } from "../open-endpoint";
import type { FormatSelection } from "../open-endpoint";
import { providerNameDraft, setNameDraft } from "../provider-drafts";
import type { ProviderDrafts } from "../provider-drafts";
import type { ProviderEdits } from "../provider-edits";
import { ConfirmedAction } from "./ConfirmedAction";
import { EndpointSettings } from "./EndpointSettings";
import type { EndpointRequests } from "./EndpointSettings";
import { ProviderFormatBar } from "./ProviderFormatBar";

interface ProviderDetailProps {
    /** Draws the directory, whose controls leave this page by `guardLeave`. */
    renderIndex: (guardLeave: GuardLeave) => ReactNode;
    provider: Provider;
    /** The API format the user opened; the first one is open without it. */
    selection: FormatSelection | undefined;
    onSelect: (selection: FormatSelection) => void;
    /** The edits of the provider with the endpoint `endpointId` open. */
    editsOf: (endpointId: string) => ProviderEdits;
    drafts: StoreApi<ProviderDrafts>;
    requests: EndpointRequests;
}

/** Settings canvas of one predefined or custom provider. */
export function ProviderDetail(props: ProviderDetailProps): ReactNode {
    const endpoint = openEndpoint(
        props.provider.endpoints,
        props.selection?.apiFormat,
    );
    return (
        endpoint !== undefined && (
            <EndpointPage
                {...props}
                endpoint={endpoint}
            />
        )
    );
}

/**
 * The name of a provider above its API formats and the settings of the open
 * endpoint, beside the reset of a predefined provider while it has changes or
 * the deletion of a custom one.
 */
function EndpointPage({
    renderIndex,
    provider,
    endpoint,
    selection,
    onSelect,
    editsOf,
    drafts,
    requests,
}: ProviderDetailProps & { endpoint: ProviderEndpoint }) {
    const { t } = useTranslation();
    const nameId = useId();
    const [removal, setRemoval] = useState<{
        apiFormat: ApiFormat;
        open: boolean;
    }>();
    const edits = editsOf(endpoint.id);
    const name = useStore(drafts, (state) =>
        providerNameDraft(state, provider.id),
    );
    const { guardLeave, guard } = useUnsavedGuard(edits);
    const removable = !provider.builtin && provider.endpoints.length > 1;

    const open = (apiFormat: ApiFormat, entering: boolean) =>
        onSelect({ providerId: provider.id, apiFormat, entering });

    const selectFormat = async (apiFormat: ApiFormat) => {
        if (await edits.leaveEndpoint()) {
            open(apiFormat, false);
        }
    };

    const addFormat = async (apiFormat: ApiFormat) => {
        open(endpoint.apiFormat, false);
        if (await edits.addEndpoint(apiFormat)) {
            open(apiFormat, true);
        }
    };

    return (
        <SettingsPage
            index={renderIndex(guardLeave)}
            title={provider.name}
            titleBadge={<Badge mono>{provider.id}</Badge>}
            actions={
                provider.builtin ? (
                    provider.resettable && (
                        <ConfirmedAction
                            label={t("provider.resetPreset")}
                            title={t("provider.resetTitle")}
                            description={t("provider.resetDescription")}
                            tone="destructive"
                            onConfirm={edits.reset}
                        />
                    )
                ) : (
                    <ConfirmedAction
                        label={t("provider.deleteProvider")}
                        title={t("provider.deleteTitle")}
                        description={t("provider.deleteDescription")}
                        tone="destructive"
                        onConfirm={edits.remove}
                    />
                )
            }
        >
            <SettingsSection layout="stacked">
                <CommitUnit onCommit={edits.commitName}>
                    <SettingsField
                        label={t("provider.name")}
                        htmlFor={nameId}
                    >
                        <Input
                            id={nameId}
                            value={name ?? provider.name}
                            onChange={(e) =>
                                setNameDraft(
                                    drafts,
                                    provider.id,
                                    e.target.value,
                                )
                            }
                            placeholder={provider.id}
                        />
                    </SettingsField>
                </CommitUnit>
            </SettingsSection>
            <ProviderFormatBar
                provider={provider}
                apiFormat={endpoint.apiFormat}
                entering={selection?.entering ?? false}
                onSelect={(apiFormat) => void selectFormat(apiFormat)}
                onAdd={(apiFormat) => void addFormat(apiFormat)}
            >
                <ContentDissolve contentKey={endpoint.apiFormat}>
                    <EndpointSettings
                        {...requests}
                        endpoint={endpoint}
                        keyRequired={provider.builtin}
                        edits={edits}
                        drafts={drafts}
                        onRemove={
                            removable
                                ? () =>
                                      setRemoval({
                                          apiFormat: endpoint.apiFormat,
                                          open: true,
                                      })
                                : undefined
                        }
                    />
                </ContentDissolve>
            </ProviderFormatBar>
            {removal !== undefined && (
                <ConfirmDialog
                    open={removal.open}
                    onOpenChange={(shown) =>
                        setRemoval({ ...removal, open: shown })
                    }
                    title={t("provider.removeFormatTitle", {
                        name: t(API_FORMAT_I18N_KEYS[removal.apiFormat]),
                    })}
                    description={t("provider.removeFormatDesc")}
                    confirmLabel={t("provider.removeFormat")}
                    cancelLabel={t("common.cancel")}
                    tone="destructive"
                    onConfirm={() => {
                        setRemoval({ ...removal, open: false });
                        open(endpoint.apiFormat, false);
                        edits.removeEndpoint();
                    }}
                />
            )}
            <UnsavedChangesGuard {...guard} />
        </SettingsPage>
    );
}
