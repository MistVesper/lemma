import type { ReactNode } from "react";

import { cn } from "@/ui/lib/cn";

/** Text that a light crosses while the work it names is `active`. */
function ShimmerText({
    active,
    children,
}: {
    active: boolean;
    children: ReactNode;
}) {
    return (
        <span
            data-slot="shimmer-text"
            className={cn(active && "shimmer-text")}
        >
            {children}
        </span>
    );
}

export { ShimmerText };
