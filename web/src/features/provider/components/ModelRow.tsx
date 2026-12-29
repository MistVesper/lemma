import type { ParseKeys } from "i18next";
import ClapperboardIcon from "lucide-react/icons/clapperboard";
import EyeIcon from "lucide-react/icons/eye";
import FileTextIcon from "lucide-react/icons/file-text";
import GlobeIcon from "lucide-react/icons/globe";
import HammerIcon from "lucide-react/icons/hammer";
import LightbulbIcon from "lucide-react/icons/lightbulb";
import MicIcon from "lucide-react/icons/mic";
import PencilIcon from "lucide-react/icons/pencil";
import Trash2Icon from "lucide-react/icons/trash";
import type { ComponentType } from "react";
import { useTranslation } from "react-i18next";

import type { ApiFormat } from "@/gen/wire/ApiFormat";
import type { Model } from "@/gen/wire/Model";
import type { ParamCatalogItem } from "@/gen/wire/ParamCatalogItem";
import { FailureLines } from "@/store/failure-notice";
import { IconButton } from "@/ui/composites/IconButton";
import { IconHint } from "@/ui/composites/IconHint";
import { ModelBrandIcon } from "@/ui/composites/ModelBrandIcon";
import { SettingsRow } from "@/ui/composites/SettingsField";
import { TruncatedText } from "@/ui/composites/TruncatedText";
import { Badge } from "@/ui/primitives/badge";
import { FieldError } from "@/ui/primitives/field";
import { Switch } from "@/ui/primitives/switch";

import { modelBrand } from "../model-brand";
import { formatContextWindow, modelCapabilities } from "../model-capabilities";
import type { ModelCapability } from "../model-capabilities";

const CAPABILITY_ICONS: Record<
    ModelCapability,
    ComponentType<{ size?: number }>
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
    image: "modelFeature.image_input.label",
    audio: "modelFeature.audio_input.label",
    video: "modelFeature.video_input.label",
    file: "modelFeature.file_input.label",
    tools: "modelFeature.tools.label",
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
 * One model of a provider: brand mark, name, its ID when the name differs,
 * capabilities, context window, edit and removal, and its enabled switch;
 * `lines` are the violations a failed save names for this row, `disabled` locks
 * its controls.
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
                    <span className="flex min-w-0 items-center gap-4">
                        <ModelBrandIcon
                            brand={modelBrand(model)}
                            fallback={model.name}
                        />
                        <span className="flex min-w-0 flex-col gap-1">
                            <span className="flex min-w-0 items-center gap-2">
                                <TruncatedText>{model.name}</TruncatedText>
                                {model.name !== model.id && (
                                    <Badge mono>{model.id}</Badge>
                                )}
                            </span>
                            <span className="flex items-center gap-2 font-normal text-text-tertiary empty:hidden">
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
                                        className="text-caption tabular-nums"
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
                <span className="flex items-center gap-1 text-text-secondary">
                    <IconButton
                        label={t("provider.editModel")}
                        disabled={disabled}
                        onClick={onEdit}
                    >
                        <PencilIcon size={14} />
                    </IconButton>
                    <IconButton
                        label={t("provider.removeModel")}
                        disabled={disabled}
                        onClick={onRemove}
                    >
                        <Trash2Icon size={14} />
                    </IconButton>
                </span>
                <Switch
                    checked={model.enabled}
                    disabled={disabled}
                    onCheckedChange={onEnabledChange}
                    aria-label={t("provider.enableNamed", { name: model.id })}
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
        <IconHint label={label}>
            <Icon size={14} />
        </IconHint>
    );
}
