import CircleQuestionMarkIcon from "lucide-react/icons/circle-question-mark";
import { useTranslation } from "react-i18next";

import type { ParamState } from "@/gen/surface/ParamState";
import { PaneSection } from "@/ui/composites/PaneSection";
import { Badge } from "@/ui/primitives/badge";
import { Button } from "@/ui/primitives/button";
import { Switch } from "@/ui/primitives/switch";
import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui/primitives/tooltip";

import type { RequestParam } from "../param-surfaces";
import { NumberParamField } from "./NumberParamField";
import { ParamChoiceSelect } from "./ParamChoiceSelect";
import { StopSequencesField } from "./StopSequencesField";

interface RequestParamRowProps {
    param: RequestParam;
    divider: "none" | "top";
    onChange: (state: ParamState) => void;
}

/**
 * One advanced request parameter: its label with a tooltip naming the wire
 * field, and a switch that sends the parameter and reveals its value controls.
 */
export function RequestParamRow({
    param,
    divider,
    onChange,
}: RequestParamRowProps) {
    const { t } = useTranslation();
    const label = t(`modelFeature.${param.name}.label`);
    return (
        <PaneSection divider={divider}>
            <div className="flex items-center justify-between gap-2">
                <span className="flex min-w-0 items-center gap-1">
                    <span className="truncate text-body text-text">
                        {label}
                    </span>
                    <Tooltip>
                        <TooltipTrigger
                            render={
                                <Button
                                    type="button"
                                    variant="quiet"
                                    size="icon-xs"
                                    aria-label={t("session.paramHelp", {
                                        name: label,
                                    })}
                                />
                            }
                        >
                            <CircleQuestionMarkIcon />
                        </TooltipTrigger>
                        <TooltipContent className="flex-col items-start">
                            <Badge mono>{param.meta.wire}</Badge>
                            <span>{t(`modelFeature.${param.name}.desc`)}</span>
                        </TooltipContent>
                    </Tooltip>
                </span>
                <Switch
                    aria-label={label}
                    checked={param.state.on}
                    onCheckedChange={(on) => onChange({ ...param.state, on })}
                />
            </div>
            {param.state.on && (
                <ParamValueField
                    param={param}
                    label={label}
                    onChange={onChange}
                />
            )}
        </PaneSection>
    );
}

function ParamValueField({
    param,
    label,
    onChange,
}: {
    param: RequestParam;
    label: string;
    onChange: (state: ParamState) => void;
}) {
    switch (param.kind) {
        case "bool":
        case "choice":
            return (
                <ParamChoiceSelect
                    param={param}
                    label={label}
                    onChange={onChange}
                />
            );
        case "int":
            return (
                <NumberParamField
                    min={param.min}
                    max={param.max}
                    step={param.step}
                    integer
                    label={label}
                    value={param.state.value}
                    onChange={(value) => onChange({ ...param.state, value })}
                />
            );
        case "float":
            return (
                <NumberParamField
                    min={param.min}
                    max={param.max}
                    step={param.step}
                    integer={false}
                    label={label}
                    value={param.state.value}
                    onChange={(value) => onChange({ ...param.state, value })}
                />
            );
        case "list":
            return (
                <StopSequencesField
                    label={label}
                    value={param.state.value}
                    max={param.maxItems}
                    onChange={(value) => onChange({ ...param.state, value })}
                />
            );
    }
}
