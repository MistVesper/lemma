import { SearchIcon } from "lucide-react";
import type { ComponentProps, Ref } from "react";

import { cn } from "@/ui/lib/cn";

type SearchFieldProps = Pick<
    ComponentProps<"input">,
    | "id"
    | "value"
    | "onChange"
    | "onKeyDown"
    | "placeholder"
    | "aria-label"
    | "aria-controls"
    | "aria-expanded"
    | "aria-autocomplete"
    | "aria-activedescendant"
    | "role"
    | "disabled"
>;

type SearchInputProps = SearchFieldProps & {
    inputRef?: Ref<HTMLInputElement> | undefined;
    variant?: "field" | "flush" | undefined;
};

/**
 * Search box with a leading magnifier icon, either filled (`field`) or
 * divider-bottom (`flush`) inside popovers.
 */
export function SearchInput({
    inputRef,
    variant = "field",
    placeholder,
    "aria-label": ariaLabel,
    ...props
}: SearchInputProps) {
    return (
        <div
            data-slot="search-input"
            data-variant={variant}
            className={cn(
                "flex items-center gap-2 transition-colors duration-fast",
                variant === "flush"
                    ? "border-b border-border px-3 py-2"
                    : "h-8 rounded-lg border border-outline/60 bg-fill px-2.5 focus-within:border-brand focus-within:ring-3 focus-within:ring-brand/25",
            )}
        >
            <SearchIcon
                aria-hidden="true"
                className="size-3.5 shrink-0 text-text-tertiary"
            />
            <input
                ref={inputRef}
                type="search"
                placeholder={placeholder}
                aria-label={ariaLabel ?? placeholder}
                className="min-w-0 flex-1 bg-transparent text-body text-text outline-none placeholder:text-text-tertiary disabled:cursor-not-allowed disabled:opacity-50"
                {...props}
            />
        </div>
    );
}
