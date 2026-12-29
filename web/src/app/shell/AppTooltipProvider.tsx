import type { ReactNode } from "react";

import { getPlatform } from "@/platform/platform";
import { TooltipProvider } from "@/ui/primitives/tooltip";

const TOOLTIP_EDGE_PADDING = 5;
const TOOLTIP_TITLEBAR_GAP = 4;

/** The tooltip provider, keeping every tooltip clear of the desktop titlebar. */
export function AppTooltipProvider({ children }: { children: ReactNode }) {
    const { titlebarHeight } = getPlatform();

    return (
        <TooltipProvider
            delay={500}
            closeDelay={0}
            timeout={400}
            collisionPadding={
                titlebarHeight > 0
                    ? { top: titlebarHeight + TOOLTIP_TITLEBAR_GAP }
                    : TOOLTIP_EDGE_PADDING
            }
        >
            {children}
        </TooltipProvider>
    );
}
