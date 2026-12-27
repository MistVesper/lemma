import { ChevronDownIcon } from "lucide-react";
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
    chevron?: boolean | undefined;
};

/** Compact sans-serif trigger pill for inline pickers and footer status toggles. */
export function PickerTrigger({
    label,
    leading,
    chevron = false,
    ...props
}: PickerTriggerProps) {
    return (
        <button
            type="button"
            data-slot="picker-trigger"
            className="inline-flex h-7 max-w-48 cursor-pointer items-center gap-1.5 rounded-full bg-fill px-2.5 font-sans text-small text-text-secondary transition-colors duration-fast outline-none select-none hover:bg-hover hover:text-text focus-visible:ring-2 focus-visible:ring-brand/60 disabled:pointer-events-none disabled:opacity-50 aria-expanded:bg-hover aria-expanded:text-text"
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
            {chevron && (
                <span
                    aria-hidden="true"
                    className="inline-flex shrink-0"
                >
                    <ChevronDownIcon size={14} />
                </span>
            )}
        </button>
    );
}
