import type { ReactNode } from "react";

import { cn } from "@/ui/lib/cn";
import { FieldDescription, FieldError } from "@/ui/primitives/field";
import { Label } from "@/ui/primitives/label";

/**
 * One setting: `label` and `description` beside its control, and above it once
 * the text would get less than 280px. `center` gives the control a column of
 * 280px to 352px in sections at least 576px wide; `top` keeps the natural width
 * of a compact control and aligns it with the label. `htmlFor` binds the label
 * to the control with that id. `error` replaces the description and styles the
 * field invalid.
 */
export function SettingsField({
    label,
    htmlFor,
    description,
    error,
    align = "center",
    children,
}: {
    label: ReactNode;
    htmlFor?: string | undefined;
    description?: ReactNode;
    error?: ReactNode;
    align?: "center" | "top" | undefined;
    children: ReactNode;
}) {
    const invalid = error !== undefined && error !== null;

    return (
        <div
            data-slot="settings-field"
            data-invalid={invalid ? "" : undefined}
            className={cn(
                "group/settings-field gap-x-4 gap-y-2 py-3",
                align === "top"
                    ? "flex flex-wrap items-start justify-between"
                    : "grid content-between @xl/settings-section:grid-cols-[minmax(17.5rem,1fr)_minmax(0,min(22rem,50%))] @xl/settings-section:items-center",
            )}
        >
            <div
                className={cn(
                    "flex min-w-0 flex-col gap-1 group-data-invalid/settings-field:text-danger",
                    align === "top" && "flex-[1_1_17.5rem]",
                )}
            >
                {htmlFor === undefined ? (
                    <div className="text-body font-medium">{label}</div>
                ) : (
                    <Label htmlFor={htmlFor}>{label}</Label>
                )}
                {invalid ? (
                    <FieldError>{error}</FieldError>
                ) : (
                    description !== undefined && (
                        <FieldDescription className="text-pretty">
                            {description}
                        </FieldDescription>
                    )
                )}
            </div>
            <div
                className={cn(
                    "flex min-w-0 items-center gap-2",
                    align === "center" && "@xl/settings-section:justify-end",
                )}
            >
                {children}
            </div>
        </div>
    );
}

/**
 * One compact row of a section: `label` with its compact controls or actions at
 * the end. `highlighted` fills the row, such as a drop target.
 */
export function SettingsRow({
    label,
    highlighted = false,
    children,
}: {
    label: ReactNode;
    highlighted?: boolean | undefined;
    children: ReactNode;
}) {
    return (
        <div
            data-slot="settings-row"
            data-highlighted={highlighted ? "" : undefined}
            className="flex items-center gap-4 rounded-md py-3 data-highlighted:bg-hover"
        >
            <div className="min-w-0 flex-1 text-body font-medium wrap-anywhere">
                {label}
            </div>
            <div className="flex shrink-0 items-center gap-2">{children}</div>
        </div>
    );
}
