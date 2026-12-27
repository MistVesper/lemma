import { cva } from "class-variance-authority";
import type { VariantProps } from "class-variance-authority";

import { cn } from "@/ui/lib/cn";

const statusDotVariants = cva("shrink-0", {
    variants: {
        tone: {
            brand: "size-1.5 rounded-full bg-brand",
            live: "live-dot",
            warning: "size-1.5 rounded-full bg-warning",
            danger: "size-1.5 rounded-full bg-danger",
            completion: "completion-mark",
            on: "size-1.5 rounded-full bg-text",
            off: "size-1.5 rounded-full bg-outline",
        },
    },
});

/**
 * Decorative state marker, hidden from assistive technology, so the state also
 * needs text beside it. `live` pulses, and `completion` is the square mark at
 * the end of a reply.
 */
function StatusDot({
    className,
    tone,
}: {
    className?: string | undefined;
    tone: NonNullable<VariantProps<typeof statusDotVariants>["tone"]>;
}) {
    return (
        <span
            aria-hidden="true"
            data-slot="status-dot"
            data-tone={tone}
            className={cn(statusDotVariants({ tone }), className)}
        />
    );
}

export { StatusDot };
