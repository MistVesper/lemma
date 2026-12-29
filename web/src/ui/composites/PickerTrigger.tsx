import ChevronDownIcon from "lucide-react/icons/chevron-down";
import type { ComponentProps, ReactNode } from "react";

type NativeTriggerProps = Pick<
    ComponentProps<"button">,
    | "id"
    | "ref"
    | "disabled"
    | "onClick"
    | "onKeyDown"
    | "onPointerDown"
    | "onFocus"
    | "onBlur"
    | "aria-label"
    | "aria-expanded"
    | "aria-controls"
    | "aria-haspopup"
>;

type PickerTriggerProps = NativeTriggerProps & {
    label: string;
    leading?: ReactNode;
    badge?: ReactNode;
    chevron?: boolean | undefined;
};

/**
 * Compact sans-serif trigger pill for inline pickers and footer status toggles.
 * `badge` follows the label and widens the pill; its `chevron` points up while
 * the popup is open.
 */
export function PickerTrigger({
    label,
    leading,
    badge,
    chevron = false,
    ...props
}: PickerTriggerProps) {
    return (
        <button
            type="button"
            data-slot="picker-trigger"
            className="group/picker-trigger inline-flex h-7 max-w-48 cursor-pointer items-center gap-1.5 rounded-full bg-fill px-2.5 font-sans text-small text-text-secondary transition-[background-color,color] duration-fast ease-enter select-none hover:bg-hover hover:text-text focus-visible:bg-hover focus-visible:text-text focus-visible:outline-hidden active:bg-selected disabled:pointer-events-none disabled:opacity-50 has-data-[slot=picker-trigger-badge]:max-w-80 data-popup-open:bg-hover data-popup-open:text-text contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid"
            {...props}
        >
            {leading !== undefined && (
                <span
                    aria-hidden="true"
                    className="inline-flex shrink-0"
                >
                    {leading}
                </span>
            )}
            <span className="min-w-0 truncate">{label}</span>
            {badge !== undefined && (
                <span
                    data-slot="picker-trigger-badge"
                    className="inline-flex shrink-0 *:bg-surface"
                >
                    {badge}
                </span>
            )}
            {chevron && (
                <span
                    aria-hidden="true"
                    className="inline-flex shrink-0 transition-transform duration-fast ease-enter group-data-popup-open/picker-trigger:rotate-180 motion-reduce:transition-none"
                >
                    <ChevronDownIcon size={14} />
                </span>
            )}
        </button>
    );
}
