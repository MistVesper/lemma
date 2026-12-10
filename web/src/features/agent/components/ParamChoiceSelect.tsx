import {
    allowedChoices,
    BOOL_CHOICES,
    WireValueSelect,
} from "@/features/provider";
import type { ParamState } from "@/features/provider";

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
    switch (param.kind) {
        case "bool":
            return (
                <WireValueSelect
                    label={label}
                    value={param.state.on ? param.state.value : undefined}
                    choices={BOOL_CHOICES}
                    onChange={(value) =>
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
                    value={param.state.on ? param.state.value : undefined}
                    choices={allowedChoices(param.config)}
                    onChange={(value) =>
                        onChange(
                            value === undefined
                                ? { ...param.state, on: false }
                                : { kind: "number", on: true, value },
                        )
                    }
                />
            );
    }
}
