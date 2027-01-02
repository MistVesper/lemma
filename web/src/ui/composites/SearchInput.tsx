import SearchIcon from "lucide-react/icons/search";
import XIcon from "lucide-react/icons/x";
import { useRef } from "react";
import type { ComponentProps, RefObject } from "react";
import { useTranslation } from "react-i18next";

import { cn } from "@/ui/lib/cn";

import { IconButton } from "./IconButton";

type SearchFieldProps = Pick<
    ComponentProps<"input">,
    | "id"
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
    value: string;
    onValueChange: (value: string) => void;
    inputRef?: RefObject<HTMLInputElement | null> | undefined;
    variant?: "field" | "flush" | undefined;
};

/**
 * Search box with a leading magnifier icon, either filled (`field`) or
 * divider-bottom (`flush`) inside popovers, and a button that clears its text.
 */
export function SearchInput({
    value,
    onValueChange,
    inputRef,
    variant = "field",
    placeholder,
    "aria-label": ariaLabel,
    ...props
}: SearchInputProps) {
    const { t } = useTranslation();
    const ownRef = useRef<HTMLInputElement>(null);
    const fieldRef = inputRef ?? ownRef;
    return (
        <div
            data-slot="search-input"
            data-variant={variant}
            className={cn(
                "flex items-center gap-2 transition-colors duration-fast",
                variant === "flush"
                    ? "h-10 border-b border-border px-3 contrast-more:has-focus-visible:border-text"
                    : "h-8 rounded-lg border border-transparent bg-fill px-2.5 focus-within:bg-hover hover:bg-hover has-focus-visible:outline-hidden contrast-more:has-focus-visible:outline-2 contrast-more:has-focus-visible:outline-offset-2 contrast-more:has-focus-visible:outline-text contrast-more:has-focus-visible:outline-solid",
            )}
        >
            <SearchIcon
                aria-hidden="true"
                className="size-3.5 shrink-0 text-text-tertiary"
            />
            <input
                ref={fieldRef}
                type="search"
                value={value}
                onChange={(event) => onValueChange(event.currentTarget.value)}
                placeholder={placeholder}
                aria-label={ariaLabel ?? placeholder}
                className={cn(
                    "min-w-0 flex-1 bg-transparent text-body text-text placeholder:text-text-tertiary disabled:cursor-not-allowed disabled:opacity-50 [&::-webkit-search-cancel-button]:hidden",
                    variant === "flush"
                        ? "focus-visible:outline-hidden"
                        : "outline-none",
                )}
                {...props}
            />
            {value !== "" && (
                <IconButton
                    label={t("provider.clearSearch")}
                    size="xs"
                    onClick={() => {
                        onValueChange("");
                        fieldRef.current?.focus();
                    }}
                >
                    <XIcon />
                </IconButton>
            )}
        </div>
    );
}
