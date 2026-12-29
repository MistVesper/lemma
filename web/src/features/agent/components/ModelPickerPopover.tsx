import { useTranslation } from "react-i18next";

import type { ModelChoice } from "@/gen/surface/ModelChoice";
import type { ParamState } from "@/gen/surface/ParamState";
import type { Provider } from "@/gen/wire/Provider";
import { API_FORMAT_SHORT_I18N_KEYS } from "@/i18n/api-format-keys";
import { AnchoredPicker } from "@/ui/composites/AnchoredPicker";
import type { AnchoredPickerGroup } from "@/ui/composites/AnchoredPicker";
import { PickerTrigger } from "@/ui/composites/PickerTrigger";
import { Badge } from "@/ui/primitives/badge";

import { pillLevel, pillParams } from "../param-surfaces";
import type { RequestParam } from "../param-surfaces";
import { PillParamRows } from "./PillParamRows";

interface ModelPickerPopoverProps {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    model: ModelChoice | null;
    providers: readonly Provider[];
    params: readonly RequestParam[];
    onSelectModel: (choice: ModelChoice) => void;
    onChangeParam: (name: string, state: ParamState) => void;
    onOpenProviders: () => void;
}

/**
 * The composer's model capsule: a searchable picker of the enabled models
 * grouped by the endpoint that offers them, with the selected model's thinking
 * and service levels above the search and the provider settings below. The
 * trigger names the model and its first switched-on level, and the API format
 * once another enabled model shares the name or ID.
 */
export function ModelPickerPopover({
    open,
    onOpenChange,
    model,
    providers,
    params,
    onSelectModel,
    onChangeParam,
    onOpenProviders,
}: ModelPickerPopoverProps) {
    const { t } = useTranslation();
    const pills = pillParams(params);
    const level = pillLevel(pills);
    const selectedEndpoint = providers
        .flatMap(({ endpoints }) => endpoints)
        .find(({ id }) => id === model?.endpointId);
    const selectedModel = selectedEndpoint?.models.find(
        ({ id }) => id === model?.model,
    );
    const name = selectedModel?.name ?? t("session.selectModel");

    const offers = providers.flatMap((provider) =>
        provider.endpoints
            .filter(({ enabled }) => enabled)
            .map((endpoint) => ({
                provider,
                endpoint,
                models: endpoint.models.filter(({ enabled }) => enabled),
            }))
            .filter(({ models }) => models.length > 0),
    );
    const sharesName =
        offers
            .flatMap(({ models }) => models)
            .filter(
                (entry) =>
                    entry.name === selectedModel?.name ||
                    entry.id === selectedModel?.id,
            ).length > 1;

    const groups = offers.map(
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
                    model?.endpointId === endpoint.id &&
                    model.model === entry.id,
                onSelect: () => {
                    onSelectModel({ endpointId: endpoint.id, model: entry.id });
                },
            })),
        }),
    );

    return (
        <AnchoredPicker
            open={open}
            onOpenChange={onOpenChange}
            header={
                pills.length === 0 ? undefined : (
                    <PillParamRows
                        params={pills}
                        onChange={onChangeParam}
                    />
                )
            }
            searchPlaceholder={t("provider.modelSearchPlaceholder")}
            emptyText={
                providers.length === 0
                    ? t("provider.emptyList")
                    : groups.length > 0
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
                    label={
                        level === undefined
                            ? name
                            : t("session.modelLevel", { model: name, level })
                    }
                    badge={
                        sharesName && selectedEndpoint !== undefined ? (
                            <Badge>
                                {t(
                                    API_FORMAT_SHORT_I18N_KEYS[
                                        selectedEndpoint.apiFormat
                                    ],
                                )}
                            </Badge>
                        ) : undefined
                    }
                    chevron
                />
            }
        />
    );
}
