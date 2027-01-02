import type { ReactNode } from "react";

import { Select } from "@/ui/composites/Select";

import { WireOptionLabel } from "./WireOptionLabel";
import type { WireOption } from "./WireOptionLabel";

interface WireValueSelectProps<Value extends string | boolean> {
    label: string;
    unsetLabel: string;
    value: Value | undefined;
    choices: readonly WireOption<Value>[];
    width?: "min" | "full" | undefined;
    onValueChange: (value: Value | undefined) => void;
}

/**
 * Picks one wire value of a parameter, or `unsetLabel` to omit its field from
 * requests.
 */
export function WireValueSelect<Value extends string | boolean>({
    label,
    unsetLabel,
    value,
    choices,
    width = "min",
    onValueChange,
}: WireValueSelectProps<Value>) {
    const items: { value: Value | null; label: ReactNode }[] = [
        { value: null, label: unsetLabel },
        ...choices.map(({ value: choice, wire, label: name }) => ({
            value: choice,
            label: (
                <WireOptionLabel
                    label={name}
                    wire={wire}
                />
            ),
        })),
    ];
    return (
        <Select
            aria-label={label}
            items={items}
            value={value ?? null}
            width={width}
            onValueChange={(next) => onValueChange(next ?? undefined)}
        />
    );
}
