import type { ReactNode } from "react";

import {
    Select as SelectRoot,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
} from "@/ui/primitives/select";

type SelectWidth = "fit" | "full" | "fill" | "min";

interface SelectOption<Value> {
    value: Value;
    label: ReactNode;
}

type SelectAccessibleName =
    | { id: string; "aria-label"?: undefined }
    | { id?: undefined; "aria-label": string };

type SelectSelection<Value> =
    | { value: Value; placeholder?: undefined }
    | { value: Value | null; placeholder: string };

type SelectProps<Value extends string | boolean | null> = SelectAccessibleName &
    SelectSelection<Value> & {
        items: readonly SelectOption<Value>[];
        onValueChange: (value: Value) => void;
        disabled?: boolean | undefined;
        "aria-invalid"?: boolean | undefined;
        width?: SelectWidth | undefined;
    };

const WIDTH_CLASSES: Record<SelectWidth, string> = {
    fit: "w-fit",
    full: "w-full",
    fill: "min-w-0 flex-1",
    min: "min-w-36",
};

/**
 * Single-choice popup select. Pass `id` (paired with a `<Label>`) or
 * `aria-label` as the accessible name, and `placeholder` when `value` can be
 * `null` without a `null` option in `items`.
 */
export function Select<Value extends string | boolean | null>({
    id,
    "aria-label": ariaLabel,
    "aria-invalid": ariaInvalid,
    items,
    value,
    onValueChange,
    placeholder,
    disabled,
    width = "fit",
}: SelectProps<Value>) {
    return (
        <SelectRoot
            items={items}
            value={value}
            disabled={disabled}
            onValueChange={(next) => {
                const matched = items.find((item) =>
                    Object.is(item.value, next),
                );
                if (matched !== undefined) {
                    onValueChange(matched.value);
                }
            }}
        >
            <SelectTrigger
                id={id}
                aria-label={ariaLabel}
                aria-invalid={ariaInvalid}
                className={WIDTH_CLASSES[width]}
            >
                <SelectValue placeholder={placeholder} />
            </SelectTrigger>
            <SelectContent>
                {items.map((item) => (
                    <SelectItem
                        key={`${typeof item.value}:${String(item.value)}`}
                        value={item.value}
                    >
                        {item.label}
                    </SelectItem>
                ))}
            </SelectContent>
        </SelectRoot>
    );
}
