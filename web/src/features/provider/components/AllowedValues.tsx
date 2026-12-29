import { Checkbox } from "@/ui/primitives/checkbox";

interface AllowedValuesProps {
    label: string;
    choices: readonly string[];
    allowed: readonly string[];
    onChange: (allowed: string[]) => void;
}

/**
 * Checkboxes picking which wire values of a parameter the model accepts; the
 * last checked value stays checked.
 */
export function AllowedValues({
    label,
    choices,
    allowed,
    onChange,
}: AllowedValuesProps) {
    const toggle = (value: string, on: boolean) =>
        onChange(
            choices.filter((choice) =>
                choice === value ? on : allowed.includes(choice),
            ),
        );
    return (
        <fieldset
            aria-label={label}
            className="flex flex-wrap gap-x-4 gap-y-2"
        >
            {choices.map((wire) => {
                const checked = allowed.includes(wire);
                return (
                    <label
                        key={wire}
                        className="flex items-center gap-2 font-mono text-small"
                    >
                        <Checkbox
                            checked={checked}
                            disabled={checked && allowed.length === 1}
                            onCheckedChange={(on) => toggle(wire, on)}
                        />
                        {wire}
                    </label>
                );
            })}
        </fieldset>
    );
}
