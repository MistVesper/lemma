import { useTranslation } from "react-i18next";

import { API_FORMAT_I18N_KEYS } from "@/features/provider";
import type { ModelChoice } from "@/gen/surface/ModelChoice";
import type { ParamState } from "@/gen/surface/ParamState";
import type { Provider } from "@/gen/wire/Provider";
import type { ProviderEndpoint } from "@/gen/wire/ProviderEndpoint";
import { AnchoredPicker, PickerTrigger } from "@/ui";
import type { AnchoredPickerGroup } from "@/ui";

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

/** The endpoints of `provider` that offer a model. */
const usableEndpoints = ({ endpoints }: Provider): ProviderEndpoint[] =>
    endpoints.filter(
        ({ enabled, models }) =>
            enabled && models.some((model) => model.enabled),
    );

/**
 * The composer's model capsule: a searchable model picker grouped by endpoint,
 * whose group names its API format when its provider offers models through
 * several, then links to disabled providers, with the selected model's thinking
 * and service levels above the search; the trigger names the model and its
 * first switched-on level.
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
    const name =
        providers
            .flatMap(({ endpoints }) => endpoints)
            .find(({ id }) => id === model?.endpointId)
            ?.models.find((entry) => entry.id === model?.model)?.name ??
        t("session.selectModel");

    const modelGroups = providers.flatMap((provider) => {
        const usable = usableEndpoints(provider);
        return usable.map((endpoint): AnchoredPickerGroup => ({
            id: endpoint.id,
            label:
                usable.length === 1
                    ? provider.name
                    : `${provider.name} · ${t(API_FORMAT_I18N_KEYS[endpoint.apiFormat])}`,
            items: endpoint.models
                .filter(({ enabled }) => enabled)
                .map((entry) => ({
                    id: `${endpoint.id}/${entry.id}`,
                    label: entry.name,
                    sublabel: entry.name === entry.id ? undefined : entry.id,
                    mono: true,
                    selected:
                        model?.endpointId === endpoint.id &&
                        model.model === entry.id,
                    onSelect: () => {
                        onSelectModel({
                            endpointId: endpoint.id,
                            model: entry.id,
                        });
                    },
                })),
        }));
    });
    const disabledGroups = providers
        .filter(({ endpoints }) => endpoints.every(({ enabled }) => !enabled))
        .map((provider): AnchoredPickerGroup => ({
            id: provider.id,
            label: provider.name,
            actionLabel: t("session.providerDisabledGoSettings"),
            onAction: () => {
                onOpenChange(false);
                onOpenProviders();
            },
            items: [],
        }));
    const hasEnabledModels = modelGroups.length > 0;

    const footerAction = hasEnabledModels
        ? undefined
        : {
              label: t("session.openProviderSettings"),
              onSelect: onOpenProviders,
          };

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
                    : hasEnabledModels
                      ? t("provider.noModels")
                      : t("session.noEnabledModels")
            }
            groups={[...modelGroups, ...disabledGroups]}
            footerAction={footerAction}
            trigger={
                <PickerTrigger
                    label={
                        level === undefined
                            ? name
                            : t("session.modelLevel", { model: name, level })
                    }
                    chevron
                />
            }
        />
    );
}
