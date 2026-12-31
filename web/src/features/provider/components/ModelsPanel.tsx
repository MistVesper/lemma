import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { Model } from "@/gen/wire/Model";
import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { Provider } from "@/gen/wire/Provider";
import type { ProviderEndpoint } from "@/gen/wire/ProviderEndpoint";
import { API_FORMAT_SHORT_I18N_KEYS } from "@/i18n/api-format-keys";
import { FailureNotice } from "@/store/failure-notice";
import { showFailureToast } from "@/store/failure-toast";
import { LoadFailure } from "@/store/LoadFailure";
import { AnchoredPicker } from "@/ui/composites/AnchoredPicker";
import type { AnchoredPickerGroup } from "@/ui/composites/AnchoredPicker";
import { PickerTrigger } from "@/ui/composites/PickerTrigger";
import { SettingsField } from "@/ui/composites/SettingsField";
import { SettingsPage } from "@/ui/composites/SettingsPage";
import { SettingsSection } from "@/ui/composites/SettingsSection";
import { Badge } from "@/ui/primitives/badge";
import { Button } from "@/ui/primitives/button";
import { Skeleton } from "@/ui/primitives/skeleton";

import { useProviders } from "../store";

interface ModelsPanelProps {
    onOpenProviders: () => void;
}

interface EndpointOffer {
    provider: Provider;
    endpoint: ProviderEndpoint;
    models: Model[];
}

/**
 * The models settings page: configures the engine-persisted default model for
 * new sessions, or falls back to automatic first-available selection.
 */
export function ModelsPanel({ onOpenProviders }: ModelsPanelProps) {
    const { t } = useTranslation();
    const { data, refresh, setDefaultModel } = useProviders();
    const [open, setOpen] = useState(false);
    const [saving, setSaving] = useState(false);

    const handleSelect = async (next: ModelChoice | null) => {
        if (saving) {
            return;
        }
        setSaving(true);
        try {
            await setDefaultModel(next);
        } catch (error) {
            showFailureToast(error, t);
        } finally {
            setSaving(false);
        }
    };

    return (
        <SettingsPage title={t("settings.models")}>
            {data.status === "loading" && (
                <output
                    aria-label={t("common.loading")}
                    className="flex flex-col gap-4"
                >
                    <Skeleton className="h-32 w-full" />
                </output>
            )}
            {data.status === "error" && (
                <LoadFailure
                    layout="page"
                    onRetry={() => void refresh()}
                >
                    <FailureNotice
                        cause={data.error}
                        t={t}
                    />
                </LoadFailure>
            )}
            {data.status === "ready" && (
                <DefaultModelSection
                    providers={data.value.list}
                    defaultModel={data.value.defaultModel}
                    open={open}
                    saving={saving}
                    onOpenChange={setOpen}
                    onSelect={(next) => void handleSelect(next)}
                    onOpenProviders={onOpenProviders}
                />
            )}
        </SettingsPage>
    );
}

function DefaultModelSection({
    providers,
    defaultModel,
    open,
    saving,
    onOpenChange,
    onSelect,
    onOpenProviders,
}: {
    providers: readonly Provider[];
    defaultModel: ModelChoice | undefined;
    open: boolean;
    saving: boolean;
    onOpenChange: (open: boolean) => void;
    onSelect: (model: ModelChoice | null) => void;
    onOpenProviders: () => void;
}) {
    const { t } = useTranslation();
    const offers: EndpointOffer[] = providers.flatMap((provider) =>
        provider.endpoints
            .filter(({ enabled }) => enabled)
            .map((endpoint) => ({
                provider,
                endpoint,
                models: endpoint.models.filter(({ enabled }) => enabled),
            }))
            .filter(({ models }) => models.length > 0),
    );
    const selectedOffer = offers.find(
        ({ endpoint }) => endpoint.id === defaultModel?.endpointId,
    );
    const selectedModel = selectedOffer?.models.find(
        ({ id }) => id === defaultModel?.model,
    );
    const isUnavailable =
        defaultModel !== undefined && selectedModel === undefined;
    const sharesName =
        selectedModel !== undefined &&
        offers
            .flatMap(({ models }) => models)
            .filter(
                (entry) =>
                    entry.name === selectedModel.name ||
                    entry.id === selectedModel.id,
            ).length > 1;

    const groups: AnchoredPickerGroup[] = [
        {
            id: "automatic",
            items: [
                {
                    id: "automatic",
                    label: t("settings.defaultModelAutomatic"),
                    selected: defaultModel === undefined,
                    onSelect: () => {
                        onSelect(null);
                    },
                },
            ],
        },
        ...offers.map(
            ({ provider, endpoint, models }): AnchoredPickerGroup => ({
                id: endpoint.id,
                label: provider.name,
                meta: t(API_FORMAT_SHORT_I18N_KEYS[endpoint.apiFormat]),
                items: models.map((entry) => ({
                    id: `${endpoint.id}/${entry.id}`,
                    label: entry.name,
                    sublabel: entry.name === entry.id ? undefined : entry.id,
                    mono: true,
                    selected:
                        defaultModel?.endpointId === endpoint.id &&
                        defaultModel.model === entry.id,
                    onSelect: () => {
                        onSelect({ endpointId: endpoint.id, model: entry.id });
                    },
                })),
            }),
        ),
    ];

    const triggerLabel =
        defaultModel === undefined
            ? t("settings.defaultModelAutomatic")
            : (selectedModel?.name ?? defaultModel.model);

    return (
        <SettingsSection layout="stacked">
            <SettingsField
                label={t("settings.defaultModelLabel")}
                description={t("settings.defaultModelDesc")}
            >
                {offers.length === 0 && defaultModel === undefined ? (
                    <div className="flex flex-wrap items-center gap-2">
                        <span className="text-small text-text-secondary">
                            {t("session.noEnabledModels")}
                        </span>
                        <Button
                            variant="outline"
                            size="sm"
                            onClick={onOpenProviders}
                        >
                            {t("session.manageProviders")}
                        </Button>
                    </div>
                ) : (
                    <AnchoredPicker
                        open={open}
                        onOpenChange={onOpenChange}
                        searchPlaceholder={t("provider.modelSearchPlaceholder")}
                        emptyText={
                            offers.length > 0
                                ? t("provider.noModels")
                                : t("session.noEnabledModels")
                        }
                        groups={groups}
                        footerAction={{
                            label: t("session.manageProviders"),
                            onSelect: onOpenProviders,
                        }}
                        trigger={
                            <PickerTrigger
                                label={triggerLabel}
                                badge={
                                    sharesName &&
                                    selectedOffer !== undefined ? (
                                        <Badge>
                                            {t(
                                                API_FORMAT_SHORT_I18N_KEYS[
                                                    selectedOffer.endpoint
                                                        .apiFormat
                                                ],
                                            )}
                                        </Badge>
                                    ) : undefined
                                }
                                chevron
                                disabled={saving}
                                aria-label={t("settings.defaultModelLabel")}
                            />
                        }
                    />
                )}
            </SettingsField>
            {isUnavailable && (
                <div className="flex flex-col gap-2">
                    <p className="text-small text-warning">
                        {t("settings.defaultModelUnavailableWarning", {
                            model: `${defaultModel.model} (${defaultModel.endpointId})`,
                        })}
                    </p>
                    {offers.length === 0 && (
                        <div className="flex flex-wrap items-center gap-2">
                            <span className="text-small text-text-secondary">
                                {t("session.noEnabledModels")}
                            </span>
                            <Button
                                variant="outline"
                                size="sm"
                                onClick={onOpenProviders}
                            >
                                {t("session.manageProviders")}
                            </Button>
                        </div>
                    )}
                </div>
            )}
        </SettingsSection>
    );
}
