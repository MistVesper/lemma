import { useState } from "react";
import type { ReactNode } from "react";

import { cn } from "@/ui/lib/cn";
import { Collapsible, CollapsibleContent } from "@/ui/primitives/collapsible";

interface ComposerFrameProps {
    /** Notice above everything else; it collapses once absent. */
    dock?: ReactNode;
    /** Status of the active run under the dock; it collapses once absent. */
    status?: ReactNode;
    input: ReactNode;
    footerStart: ReactNode;
    footerEnd: ReactNode;
    /**
     * Layer over the input and footer, which it dims and makes inert; it takes
     * the place of `footerEnd`, which it hides.
     */
    overlay?: ReactNode;
}

/**
 * Raised frame of a message composer. Text of every band starts 16px from the
 * frame, and the frame shows the focus of the textarea in `input`.
 */
export function ComposerFrame({
    dock,
    status,
    input,
    footerStart,
    footerEnd,
    overlay,
}: ComposerFrameProps) {
    const covered = overlay !== undefined;

    return (
        <div
            data-slot="composer-frame"
            className="w-full overflow-hidden rounded-xl border border-border bg-surface shadow-raised has-[textarea:focus-visible]:outline-hidden contrast-more:has-[textarea:focus-visible]:outline-2 contrast-more:has-[textarea:focus-visible]:outline-offset-2 contrast-more:has-[textarea:focus-visible]:outline-text contrast-more:has-[textarea:focus-visible]:outline-solid"
        >
            <FrameBand>{dock}</FrameBand>
            <FrameBand>{status}</FrameBand>
            <div className="relative">
                <div
                    inert={covered}
                    className={cn(
                        "transition-opacity duration-fast motion-reduce:transition-none",
                        covered && "opacity-50",
                    )}
                >
                    {input}
                    <div className="flex flex-wrap items-center gap-x-2 gap-y-1 px-2.5 pb-2.5">
                        <div className="flex min-w-0 flex-auto flex-wrap items-center gap-1">
                            {footerStart}
                        </div>
                        <div
                            className={cn(
                                "ml-auto flex min-w-0 shrink-0 items-center gap-2 transition-opacity duration-fast motion-reduce:transition-none",
                                covered && "pointer-events-none opacity-0",
                            )}
                        >
                            {footerEnd}
                        </div>
                    </div>
                </div>
                {overlay}
            </div>
        </div>
    );
}

/** A band that keeps its last content on screen while it collapses. */
function FrameBand({ children }: { children: ReactNode }) {
    const present = children !== undefined;
    const [shown, setShown] = useState(children);
    if (present && children !== shown) {
        setShown(children);
    }

    return (
        <Collapsible open={present}>
            <CollapsibleContent inert={!present}>
                <div className="border-b border-border bg-surface-low py-1.5 pr-2.5 pl-4">
                    {shown}
                </div>
            </CollapsibleContent>
        </Collapsible>
    );
}
