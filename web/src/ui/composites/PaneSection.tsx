import { useId } from "react";
import type { ReactNode } from "react";

import { cn } from "@/ui/lib/cn";

/**
 * A section of a drawer, dialog, or parameter pane, named by its optional
 * `title`. `divider` draws a hairline: `top` separates it from the section
 * before it, and `bottom` makes it a band above the content of its pane.
 */
export function PaneSection({
    title,
    description,
    divider,
    children,
}: {
    title?: string | undefined;
    description?: string | undefined;
    divider: "none" | "top" | "bottom";
    children: ReactNode;
}) {
    const titleId = useId();

    return (
        <section
            data-slot="pane-section"
            aria-labelledby={title === undefined ? undefined : titleId}
            className={cn(
                "flex min-w-0 flex-col gap-2",
                divider === "top" && "border-t border-border pt-4",
                divider === "bottom" && "border-b border-border px-4 py-3",
            )}
        >
            {title !== undefined && (
                <div className="flex flex-col gap-1">
                    <h3
                        id={titleId}
                        className="text-body font-medium text-text"
                    >
                        {title}
                    </h3>
                    {description !== undefined && (
                        <p className="text-small text-text-secondary">
                            {description}
                        </p>
                    )}
                </div>
            )}
            {children}
        </section>
    );
}
