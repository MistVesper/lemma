import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import {
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
} from "@/ui/primitives/select";

interface WireValueSelectProps<Value extends string | boolean> {
    label: string;
    value: Value | undefined;
    choices: readonly (readonly [value: Value, wire: string])[];
    onChange: (value: Value | undefined) => void;
}

/**
 * Picks one wire value of a parameter, or "Not sent" to omit its field from
 * requests.
 */
export function WireValueSelect<Value extends string | boolean>({
    label,
    value,
    choices,
    onChange,
}: WireValueSelectProps<Value>) {
    const { t } = useTranslation();
    const items: { value: Value | null; label: ReactNode }[] = [
        { value: null, label: t("provider.notSent") },
        ...choices.map(([choice, wire]) => ({
            value: choice,
            label: <span className="font-mono">{wire}</span>,
        })),
    ];
    return (
        <Select
            items={items}
            value={value ?? null}
            onValueChange={(next) => onChange(next ?? undefined)}
        >
            <SelectTrigger
                aria-label={label}
                className="min-w-36"
            >
                <SelectValue />
            </SelectTrigger>
            <SelectContent>
                {items.map((item) => (
                    <SelectItem
                        key={String(item.value)}
                        value={item.value}
                    >
                        {item.label}
                    </SelectItem>
                ))}
            </SelectContent>
        </Select>
    );
}
