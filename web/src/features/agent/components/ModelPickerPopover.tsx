import { useTranslation } from "react-i18next";

import type { ModelChoice } from "@/gen/surface/ModelChoice";
import type { ParamState } from "@/gen/surface/ParamState";
import type { Provider } from "@/gen/wire/Provider";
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

const hasUsableModel = ({ enabled, models }: Provider): boolean =>
    enabled && models.some((model) => model.enabled);

/**
 * The composer's model capsule: a searchable model picker grouped by provider,
 * those with enabled models first, then links to disabled ones, with the
 * selected model's thinking and service levels above the search; the trigger
 * names the model and its first switched-on level.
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
            .find((provider) => provider.id === model?.providerId)
            ?.models.find((entry) => entry.id === model?.model)?.name ??
        t("session.selectModel");

    const ordered = [
        ...providers.filter((provider) => hasUsableModel(provider)),
        ...providers.filter((provider) => !hasUsableModel(provider)),
    ];
    const groups: AnchoredPickerGroup[] = ordered.flatMap((provider) => {
        if (!provider.enabled) {
            return [
                {
                    id: provider.id,
                    label: provider.name,
                    actionLabel: t("session.providerDisabledGoSettings"),
                    onAction: () => {
                        onOpenChange(false);
                        onOpenProviders();
                    },
                    items: [],
                },
            ];
        }
        const models = provider.models.filter(({ enabled }) => enabled);
        if (models.length === 0) {
            return [];
        }
        return [
            {
                id: provider.id,
                label: provider.name,
                items: models.map((entry) => ({
                    id: `${provider.id}:${entry.id}`,
                    label: entry.name,
                    sublabel: entry.name === entry.id ? undefined : entry.id,
                    mono: true,
                    selected:
                        model?.providerId === provider.id &&
                        model.model === entry.id,
                    onSelect: () => {
                        onSelectModel({
                            providerId: provider.id,
                            model: entry.id,
                        });
                    },
                })),
            },
        ];
    });

    const hasEnabledModels = providers.some((provider) =>
        hasUsableModel(provider),
    );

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
            groups={groups}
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
