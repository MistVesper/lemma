import * as React from "react";

import { cn } from "@/ui/lib/cn";

function Label({ className, ...props }: React.ComponentProps<"label">) {
    return (
        // oxlint-disable-next-line jsx-a11y/label-has-associated-control -- callers bind the control through htmlFor in props
        <label
            data-slot="label"
            className={cn(
                "flex items-center gap-2 text-body font-medium select-none",
                className,
            )}
            {...props}
        />
    );
}

export { Label };
