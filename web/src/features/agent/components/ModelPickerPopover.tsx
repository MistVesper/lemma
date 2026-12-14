import { useTranslation } from "react-i18next";

import type {
    ModelProviderGroup,
    ParamState,
    RequestParam,
} from "@/features/provider";
import { AnchoredPicker, PickerTrigger } from "@/ui";
import type { AnchoredPickerGroup } from "@/ui";

import { pillLevel, pillParams } from "../param-surfaces";
import type { ModelSelection } from "../useModelSelection";
import { PillParamRows } from "./PillParamRows";

type PickerProviderGroup = Pick<
    ModelProviderGroup,
    "id" | "name" | "enabled"
> & { models: readonly { id: string; name: string }[] };

interface ModelPickerPopoverProps {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    model: ModelSelection | null;
    providers: PickerProviderGroup[];
    params: RequestParam[];
    onSelectModel: (selection: ModelSelection) => void;
    onChangeParam: (name: string, state: ParamState) => void;
    onOpenProviders: () => void;
}

/**
 * The composer's model capsule: a searchable model picker grouped by provider,
 * including disabled provider links, with the selected model's thinking and
 * service levels above the search; the trigger names the model and its first
 * switched-on level.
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

    const groups: AnchoredPickerGroup[] = providers.flatMap((provider) => {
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
        if (provider.models.length === 0) {
            return [];
        }
        return [
            {
                id: provider.id,
                label: provider.name,
                items: provider.models.map((entry) => ({
                    id: `${provider.id}:${entry.id}`,
                    label: entry.name,
                    ...(entry.name === entry.id ? {} : { sublabel: entry.id }),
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

    const hasEnabledModels = providers.some(
        (provider) => provider.enabled && provider.models.length > 0,
    );

    const footerAction = hasEnabledModels
        ? undefined
        : { label: t("session.noModelAction"), onSelect: onOpenProviders };

    return (
        <AnchoredPicker
            open={open}
            onOpenChange={onOpenChange}
            side="top"
            header={
                pills.length === 0 ? undefined : (
                    <PillParamRows
                        params={pills}
                        onChange={onChangeParam}
                    />
                )
            }
            searchPlaceholder={t("session.filterModels")}
            emptyText={
                providers.length === 0
                    ? t("session.noProvider")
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
