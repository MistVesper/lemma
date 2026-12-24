import { useTranslation } from "react-i18next";

import type { ParamState } from "@/gen/surface/ParamState";

import type { ChoiceParam } from "../param-surfaces";
import { ParamChoiceSelect } from "./ParamChoiceSelect";

interface PillParamRowsProps {
    params: ChoiceParam[];
    onChange: (name: string, state: ParamState) => void;
}

/**
 * The selected model's thinking and service levels, each picking a wire value
 * or leaving its field unsent.
 */
export function PillParamRows({ params, onChange }: PillParamRowsProps) {
    const { t } = useTranslation();
    return (
        <div className="flex flex-col gap-0.5">
            {params.map((param) => {
                const label = t(`modelFeature.${param.name}.label`);
                return (
                    <div
                        key={param.name}
                        className="flex items-center justify-between gap-3 pl-2"
                    >
                        <span className="min-w-0 truncate text-small text-muted-foreground">
                            {label}
                        </span>
                        <ParamChoiceSelect
                            param={param}
                            label={label}
                            onChange={(state) => onChange(param.name, state)}
                        />
                    </div>
                );
            })}
        </div>
    );
}
