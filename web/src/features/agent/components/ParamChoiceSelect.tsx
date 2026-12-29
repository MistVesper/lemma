import { useTranslation } from "react-i18next";

import type { ParamState } from "@/gen/surface/ParamState";
import { BOOL_CHOICES } from "@/i18n/model-feature-keys";
import { WireValueSelect } from "@/ui/composites/WireValueSelect";

import type { ChoiceParam } from "../param-surfaces";

interface ParamChoiceSelectProps {
    param: ChoiceParam;
    label: string;
    onChange: (state: ParamState) => void;
}

/**
 * Picks the wire value a bool or choice parameter sends, or "Not sent" to
 * switch it off.
 */
export function ParamChoiceSelect({
    param,
    label,
    onChange,
}: ParamChoiceSelectProps) {
    const { t } = useTranslation();
    const unsetLabel = t("provider.notSent");
    switch (param.kind) {
        case "bool":
            return (
                <WireValueSelect
                    label={label}
                    unsetLabel={unsetLabel}
                    value={param.state.on ? param.state.value : undefined}
                    choices={BOOL_CHOICES}
                    onValueChange={(value) =>
                        onChange(
                            value === undefined
                                ? { ...param.state, on: false }
                                : { kind: "bool", on: true, value },
                        )
                    }
                />
            );
        case "choice":
            return (
                <WireValueSelect
                    label={label}
                    unsetLabel={unsetLabel}
                    value={param.state.on ? param.state.value : undefined}
                    choices={param.values.map((v) => [v, v] as const)}
                    onValueChange={(value) =>
                        onChange(
                            value === undefined
                                ? { ...param.state, on: false }
                                : { kind: "choice", on: true, value },
                        )
                    }
                />
            );
    }
}
