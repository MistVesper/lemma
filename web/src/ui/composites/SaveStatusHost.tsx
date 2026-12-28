import { useState } from "react";
import type { ReactNode } from "react";

import { SaveStatusSlotContext } from "@/ui/hooks/useSaveStatusSlot";

/**
 * Collects the `SaveStatusPill` of the page in `children` after the page, so it
 * floats at the top center of the nearest positioned pane.
 */
export function SaveStatusHost({ children }: { children: ReactNode }) {
    const [slot, setSlot] = useState<HTMLElement | null>(null);

    return (
        <SaveStatusSlotContext value={slot}>
            {children}
            <div
                ref={setSlot}
                data-slot="save-status-host"
            />
        </SaveStatusSlotContext>
    );
}
