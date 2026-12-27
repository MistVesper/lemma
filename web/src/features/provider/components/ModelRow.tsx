import type { ParseKeys } from "i18next";
import type { ComponentType, ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import { FailureLines } from "@/store/failure-notice";
import {
    ClapperboardIcon,
    EyeIcon,
    FieldError,
    FileTextIcon,
    GlobeIcon,
    HammerIcon,
    LightbulbIcon,
    MicIcon,
    ModelBrandIcon,
    PencilIcon,
    SettingsRow,
    Switch,
    Trash2Icon,
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui";

import { modelBrand } from "../model-brand";
import { formatContextWindow, modelCapabilities } from "../model-capabilities";
import type { ModelCapability } from "../model-capabilities";
import type { Model, ParamCatalogItem } from "../store";

const CAPABILITY_ICONS: Record<
    ModelCapability,
    ComponentType<{ size?: number; "aria-label"?: string }>
> = {
    image: EyeIcon,
    audio: MicIcon,
    video: ClapperboardIcon,
    file: FileTextIcon,
    tools: HammerIcon,
    reasoning: LightbulbIcon,
    web: GlobeIcon,
};

const CAPABILITY_LABELS: Record<ModelCapability, ParseKeys> = {
    image: "provider.capabilityImage",
    audio: "provider.capabilityAudio",
    video: "provider.capabilityVideo",
    file: "provider.capabilityFile",
    tools: "provider.capabilityTools",
    reasoning: "provider.capabilityReasoning",
    web: "provider.capabilityWeb",
};

interface ModelRowProps {
    model: Model;
    apiFormat: ApiFormat;
    paramCatalog: readonly ParamCatalogItem[];
    lines: readonly string[];
    detail: string;
    disabled: boolean;
    onEnabledChange: (enabled: boolean) => void;
    onEdit: () => void;
    onRemove: () => void;
}

/**
 * One model of a provider: brand mark, name and id, capability badges, context
 * window, edit and removal, and its enabled switch; `lines` are the violations
 * a failed save names for this row, `disabled` locks its controls.
 */
export function ModelRow({
    model,
    apiFormat,
    paramCatalog,
    lines,
    detail,
    disabled,
    onEnabledChange,
    onEdit,
    onRemove,
}: ModelRowProps) {
    const { t } = useTranslation();
    return (
        <fieldset
            aria-label={model.id}
            className="min-w-0"
        >
            <SettingsRow
                label={
                    <span className="flex min-w-0 items-center gap-2.5">
                        <ModelBrandIcon
                            brand={modelBrand(model)}
                            fallback={model.name}
                        />
                        <span className="flex min-w-0 flex-col gap-1">
                            <span className="flex min-w-0 items-center gap-2">
                                <span className="truncate">{model.name}</span>
                                <code className="truncate rounded-sm bg-fill px-1.5 py-0.5 font-mono text-caption font-normal text-text-secondary">
                                    {model.id}
                                </code>
                            </span>
                            <span className="flex items-center gap-1.5 font-normal text-text-secondary empty:hidden">
                                {modelCapabilities(
                                    model,
                                    apiFormat,
                                    paramCatalog,
                                ).map((capability) => (
                                    <CapabilityIcon
                                        key={capability}
                                        capability={capability}
                                    />
                                ))}
                                {model.contextWindow !== undefined && (
                                    <span
                                        aria-label={t("provider.contextWindow")}
                                        className="rounded-sm bg-fill px-1.5 font-mono text-caption tabular-nums"
                                    >
                                        {formatContextWindow(
                                            model.contextWindow,
                                        )}
                                    </span>
                                )}
                            </span>
                        </span>
                    </span>
                }
            >
                <span className="flex items-center">
                    <RowAction
                        label={t("provider.editModel")}
                        icon={<PencilIcon size={14} />}
                        disabled={disabled}
                        onClick={onEdit}
                    />
                    <RowAction
                        label={t("provider.removeModel")}
                        icon={<Trash2Icon size={14} />}
                        disabled={disabled}
                        onClick={onRemove}
                    />
                </span>
                <Switch
                    checked={model.enabled}
                    disabled={disabled}
                    onCheckedChange={onEnabledChange}
                    aria-label={`${model.id} ${t("provider.enableModel")}`}
                />
            </SettingsRow>
            {lines.length > 0 && (
                <FieldError>
                    <FailureLines
                        lines={lines}
                        detail={detail}
                        t={t}
                    />
                </FieldError>
            )}
        </fieldset>
    );
}

function CapabilityIcon({ capability }: { capability: ModelCapability }) {
    const { t } = useTranslation();
    const Icon = CAPABILITY_ICONS[capability];
    const label = t(CAPABILITY_LABELS[capability]);
    return (
        <Tooltip>
            <TooltipTrigger render={<span className="inline-flex" />}>
                <Icon
                    size={14}
                    aria-label={label}
                />
            </TooltipTrigger>
            <TooltipContent>{label}</TooltipContent>
        </Tooltip>
    );
}

function RowAction({
    label,
    icon,
    disabled,
    onClick,
}: {
    label: string;
    icon: ReactNode;
    disabled: boolean;
    onClick: () => void;
}) {
    return (
        <Tooltip>
            <TooltipTrigger
                render={
                    <button
                        type="button"
                        aria-label={label}
                        disabled={disabled}
                        onClick={onClick}
                        className="inline-flex size-6 cursor-pointer items-center justify-center rounded-md text-text-tertiary transition-colors duration-fast group-hover/settings-row:text-text group-has-focus-visible/settings-row:text-text hover:bg-hover focus-visible:bg-hover focus-visible:outline-hidden active:bg-selected contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid"
                    />
                }
            >
                {icon}
            </TooltipTrigger>
            <TooltipContent>{label}</TooltipContent>
        </Tooltip>
    );
}
