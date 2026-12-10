import { Checkbox } from "@lemma/ui";

import type { EnumChoices } from "../feature-catalog/feature-spec";

interface AllowedValuesProps {
    label: string;
    choices: EnumChoices;
    allowed: readonly number[];
    onChange: (allowed: number[]) => void;
}

/**
 * Checkboxes picking which wire values of a feature the model accepts; the last
 * checked value stays checked.
 */
export function AllowedValues({
    label,
    choices,
    allowed,
    onChange,
}: AllowedValuesProps) {
    const toggle = (value: number, on: boolean) =>
        onChange(
            choices
                .map(([choice]) => choice)
                .filter((choice) =>
                    choice === value ? on : allowed.includes(choice),
                ),
        );
    return (
        <fieldset
            aria-label={label}
            className="flex flex-wrap gap-x-3 gap-y-1.5"
        >
            {choices.map(([value, wire]) => {
                const checked = allowed.includes(value);
                return (
                    <label
                        key={value}
                        className="flex items-center gap-1.5 font-mono text-small"
                    >
                        <Checkbox
                            checked={checked}
                            disabled={checked && allowed.length === 1}
                            onCheckedChange={(on) => toggle(value, on)}
                        />
                        {wire}
                    </label>
                );
            })}
        </fieldset>
    );
}
