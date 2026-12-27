import type { ReactNode } from "react";

import { cn } from "@/ui/lib/cn";

/** An icon that makes one full turn each time `turns` increases. */
function SpinOnce({ turns, children }: { turns: number; children: ReactNode }) {
    return (
        <span
            key={turns}
            data-slot="spin-once"
            className={cn(
                "grid place-items-center",
                turns > 0 && "animate-spin-once",
            )}
        >
            {children}
        </span>
    );
}

export { SpinOnce };
