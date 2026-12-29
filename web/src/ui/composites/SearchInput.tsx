import SearchIcon from "lucide-react/icons/search";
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
                    ? "border-b border-border px-3 py-2 contrast-more:has-focus-visible:border-text"
                    : "h-8 rounded-lg border border-transparent bg-fill px-2.5 focus-within:bg-hover hover:bg-hover has-focus-visible:outline-hidden contrast-more:has-focus-visible:outline-2 contrast-more:has-focus-visible:outline-offset-2 contrast-more:has-focus-visible:outline-text contrast-more:has-focus-visible:outline-solid",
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
                className={cn(
                    "min-w-0 flex-1 bg-transparent text-body text-text placeholder:text-text-tertiary disabled:cursor-not-allowed disabled:opacity-50",
                    variant === "flush"
                        ? "focus-visible:outline-hidden"
                        : "outline-none",
                )}
                {...props}
            />
        </div>
    );
}
