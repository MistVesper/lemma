import { useEffect, useRef, useState } from "react";

import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui/primitives/tooltip";

/**
 * One line of text that ends in an ellipsis when it does not fit; only then it
 * takes keyboard focus and shows the whole text in a tooltip.
 */
export function TruncatedText({ children }: { children: string }) {
    return (
        <MeasuredText
            key={children}
            text={children}
        />
    );
}

function MeasuredText({ text }: { text: string }) {
    const lineRef = useRef<HTMLSpanElement>(null);
    const [truncated, setTruncated] = useState(false);

    useEffect(() => {
        const line = lineRef.current;
        if (line === null) {
            return;
        }
        const observer = new ResizeObserver(() => {
            setTruncated(line.scrollWidth > line.clientWidth);
        });
        observer.observe(line);
        return () => observer.disconnect();
    }, []);

    return (
        <Tooltip disabled={!truncated}>
            <TooltipTrigger
                tabIndex={truncated ? 0 : undefined}
                render={
                    <span
                        ref={lineRef}
                        data-truncated={truncated ? "" : undefined}
                        className="block min-w-0 truncate rounded-sm focus-visible:bg-hover focus-visible:outline-hidden contrast-more:focus-visible:outline-2 contrast-more:focus-visible:-outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid"
                    />
                }
            >
                {text}
            </TooltipTrigger>
            <TooltipContent>
                <span className="min-w-0 wrap-anywhere">{text}</span>
            </TooltipContent>
        </Tooltip>
    );
}
