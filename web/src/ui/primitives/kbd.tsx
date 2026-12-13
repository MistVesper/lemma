import * as React from "react";

import { cn } from "@/ui/lib/cn";

function Kbd({ className, ...props }: React.ComponentProps<"kbd">) {
    return (
        <kbd
            data-slot="kbd"
            className={cn(
                "pointer-events-none inline-flex h-5 items-center justify-center gap-0.5 rounded-sm border border-border bg-muted px-1.5 font-sans text-caption font-medium text-muted-foreground select-none",
                className,
            )}
            {...props}
        />
    );
}

export { Kbd };
