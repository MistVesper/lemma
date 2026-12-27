import type { ComponentProps } from "react";

import { cn } from "@/ui/lib/cn";

/**
 * Multi-line text field that grows with its content. It has no fill or focus
 * outline of its own, so the frame around it shows the focus.
 */
function Textarea({ className, ...props }: ComponentProps<"textarea">) {
    return (
        <textarea
            data-slot="textarea"
            className={cn(
                "block field-sizing-content max-h-48 min-h-14 w-full min-w-0 resize-none bg-transparent px-4 pt-3 pb-2 text-reading text-text outline-none placeholder:text-text-tertiary disabled:cursor-not-allowed disabled:opacity-50",
                className,
            )}
            {...props}
        />
    );
}

export { Textarea };
