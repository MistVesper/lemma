import {
    CircleQuestionMarkIcon,
    Switch,
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@lemma/ui";
import { useTranslation } from "react-i18next";

import { allowedChoices, WireValueSelect } from "@/features/provider";
import type { ParamState, RequestParam } from "@/features/provider";

import { NumberParamField } from "./NumberParamField";
import { ParamChoiceSelect } from "./ParamChoiceSelect";
import { StopSequencesField } from "./StopSequencesField";

interface RequestParamRowProps {
    param: RequestParam;
    onChange: (state: ParamState) => void;
}

/**
 * One advanced request parameter: its label with a tooltip naming the wire
 * field, and a switch that sends the parameter and reveals its value controls.
 */
export function RequestParamRow({ param, onChange }: RequestParamRowProps) {
    const { t } = useTranslation();
    const label = t(`modelFeature.${param.name}.label`);
    return (
        <div className="flex flex-col gap-2.5 border-b border-border py-3 last:border-b-0">
            <div className="flex items-center justify-between gap-3">
                <span className="flex min-w-0 items-center gap-1.5">
                    <span className="truncate text-body text-foreground">
                        {label}
                    </span>
                    <Tooltip>
                        <TooltipTrigger
                            render={
                                <button
                                    type="button"
                                    aria-label={t("session.paramHelp", {
                                        name: label,
                                    })}
                                    className="inline-flex shrink-0 cursor-help rounded-full text-subtle-foreground transition-colors outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-brand/60"
                                />
                            }
                        >
                            <CircleQuestionMarkIcon size={14} />
                        </TooltipTrigger>
                        <TooltipContent className="flex-col items-start">
                            <code className="rounded-sm bg-background/15 px-1 font-mono">
                                {param.spec.wire}
                            </code>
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
        </div>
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
    const { t } = useTranslation();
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
        case "number":
            return (
                <NumberParamField
                    config={param.config}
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
                    max={param.config.maxSequences}
                    onChange={(value) => onChange({ ...param.state, value })}
                />
            );
        case "cache":
            return (
                <div className="flex flex-col gap-2">
                    {param.config.modes.length > 0 && (
                        <div className="flex items-center justify-between gap-3">
                            <span className="text-small text-muted-foreground">
                                {t("session.cacheMode")}
                            </span>
                            <WireValueSelect
                                label={t("session.cacheMode")}
                                value={param.state.mode}
                                choices={param.config.modes}
                                onChange={(mode) =>
                                    onChange({ ...param.state, mode })
                                }
                            />
                        </div>
                    )}
                    <div className="flex items-center justify-between gap-3">
                        <span className="text-small text-muted-foreground">
                            {t("session.cacheTtl")}
                        </span>
                        <WireValueSelect
                            label={t("session.cacheTtl")}
                            value={param.state.ttl}
                            choices={allowedChoices(param.config)}
                            onChange={(ttl) =>
                                onChange({ ...param.state, ttl })
                            }
                        />
                    </div>
                </div>
            );
    }
}
