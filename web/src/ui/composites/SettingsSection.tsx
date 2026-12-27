import { useId } from "react";
import type { ReactNode } from "react";

import { cn } from "@/ui/lib/cn";
import { FieldError } from "@/ui/primitives/field";

/**
 * A settings section on the page background, named by its `title`. `split` puts
 * the heading and `actions` in a 176px aside beside the rows on wide screens;
 * `stacked` puts them in one bar above the rows, which get the full width.
 */
export function SettingsSection({
    layout = "split",
    title,
    description,
    meta,
    actions,
    error,
    footer,
    children,
}: {
    layout?: "split" | "stacked" | undefined;
    title?: ReactNode;
    description?: ReactNode;
    meta?: ReactNode;
    actions?: ReactNode;
    error?: ReactNode;
    footer?: ReactNode;
    children: ReactNode;
}) {
    const titleId = useId();
    const stacked = layout === "stacked";
    const hasError = error !== undefined && error !== null;
    const hasHeading =
        title !== undefined || description !== undefined || meta !== undefined;

    return (
        <section
            data-slot="settings-section"
            data-layout={layout}
            aria-labelledby={title === undefined ? undefined : titleId}
            className={cn(
                "grid grid-cols-1 gap-x-6 gap-y-2",
                !stacked && "lg:grid-cols-[11rem_1fr]",
            )}
        >
            {(hasHeading || actions !== undefined || !stacked) && (
                <div
                    className={cn(
                        "flex min-w-0 gap-2",
                        stacked
                            ? "flex-wrap items-center justify-end"
                            : "flex-col",
                    )}
                >
                    {hasHeading && (
                        <div
                            className={cn(
                                "flex min-w-0 flex-col gap-1",
                                stacked && "flex-auto",
                            )}
                        >
                            {title !== undefined && (
                                <h2
                                    id={titleId}
                                    className="text-title text-text"
                                >
                                    {title}
                                </h2>
                            )}
                            {description !== undefined && (
                                <p className="text-small text-text-secondary">
                                    {description}
                                </p>
                            )}
                            {meta !== undefined && (
                                <div className="text-caption text-text-tertiary">
                                    {meta}
                                </div>
                            )}
                        </div>
                    )}
                    {actions !== undefined && (
                        <div className="flex min-w-0 flex-wrap items-center gap-2">
                            {actions}
                        </div>
                    )}
                </div>
            )}
            <div className="flex min-w-0 flex-col gap-4">
                <div className="@container/settings-section flex flex-col">
                    {children}
                </div>
                {hasError && <FieldError>{error}</FieldError>}
                {footer}
            </div>
        </section>
    );
}
