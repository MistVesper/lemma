import { ArrowDownIcon } from "lucide-react";
import {
    useCallback,
    useEffect,
    useMemo,
    useRef,
    useState,
    useSyncExternalStore,
} from "react";
import type { ReactNode, UIEvent } from "react";
import { StickToBottom, useStickToBottomContext } from "use-stick-to-bottom";

import { cn } from "@/ui/lib/cn";
import { Button } from "@/ui/primitives/button";
import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui/primitives/tooltip";

import { FollowScrollContext } from "./useFollowScroll";

const REDUCED_MOTION_QUERY = "(prefers-reduced-motion: reduce)";

function subscribeReducedMotion(onStoreChange: () => void): () => void {
    const mql = window.matchMedia(REDUCED_MOTION_QUERY);
    mql.addEventListener("change", onStoreChange);
    return () => mql.removeEventListener("change", onStoreChange);
}

function getReducedMotionSnapshot(): boolean {
    return window.matchMedia(REDUCED_MOTION_QUERY).matches;
}

function usePrefersReducedMotion(): boolean {
    return useSyncExternalStore(
        subscribeReducedMotion,
        getReducedMotionSnapshot,
    );
}

interface FollowScrollProps {
    followTrigger: unknown;
    scrollToBottomLabel: string;
    overlay?: ReactNode;
    children: ReactNode;
}

function FollowScrollContent({
    followTrigger,
    scrollToBottomLabel,
    overlay,
    children,
}: FollowScrollProps) {
    const { scrollRef, contentRef, isAtBottom, scrollToBottom } =
        useStickToBottomContext();
    const behavior = usePrefersReducedMotion() ? "instant" : "smooth";
    const [stuck, setStuck] = useState(false);
    const followedRef = useRef(followTrigger);
    const rafRef = useRef<number | null>(null);

    useEffect(
        () => () => {
            if (rafRef.current !== null) {
                cancelAnimationFrame(rafRef.current);
            }
        },
        [],
    );

    const scrollToEnd = useCallback(
        () => scrollToBottom(behavior),
        [behavior, scrollToBottom],
    );

    useEffect(() => {
        if (followTrigger !== followedRef.current) {
            followedRef.current = followTrigger;
            void scrollToEnd();
        }
    }, [followTrigger, scrollToEnd]);

    const scroll = useMemo(
        () => ({
            scrollIntoView: (selector: string) => {
                scrollRef.current
                    ?.querySelector<HTMLElement>(selector)
                    ?.scrollIntoView({ behavior, block: "start" });
            },
        }),
        [behavior, scrollRef],
    );

    const handleScroll = (event: UIEvent<HTMLDivElement>) => {
        const container = event.currentTarget;
        if (rafRef.current !== null) {
            return;
        }
        rafRef.current = requestAnimationFrame(() => {
            rafRef.current = null;
            const containerTop = container.getBoundingClientRect().top;
            const stickies = container.querySelectorAll<HTMLElement>(
                "[data-follow-sticky]",
            );
            setStuck(
                container.scrollTop > 0 &&
                    Array.from(stickies).some(
                        (sticky) =>
                            sticky.getBoundingClientRect().top <=
                            containerTop + 12,
                    ),
            );
        });
    };

    return (
        <FollowScrollContext value={scroll}>
            <div
                ref={scrollRef}
                data-slot="follow-scroll"
                onScroll={handleScroll}
                className="min-h-0 flex-1 overflow-y-auto"
            >
                <div
                    aria-hidden="true"
                    data-slot="follow-scroll-shade"
                    data-stuck={stuck ? "" : undefined}
                    className={cn(
                        "pointer-events-none sticky top-0 z-20 -mb-8 h-8 bg-linear-to-b from-canvas to-transparent transition-opacity duration-fast",
                        stuck ? "opacity-100" : "opacity-0",
                    )}
                />
                <div ref={contentRef}>{children}</div>
            </div>
            {!isAtBottom && (
                <Tooltip>
                    <TooltipTrigger
                        render={
                            <Button
                                type="button"
                                variant="outline"
                                size="icon"
                                aria-label={scrollToBottomLabel}
                                onClick={() => {
                                    void scrollToEnd();
                                }}
                                className="absolute bottom-4 left-1/2 z-20 size-8 -translate-x-1/2 animate-in rounded-full border bg-surface-high shadow-overlay duration-fast ease-enter fade-in-0 zoom-in-95 hover:bg-hover"
                            />
                        }
                    >
                        <ArrowDownIcon />
                    </TooltipTrigger>
                    <TooltipContent>{scrollToBottomLabel}</TooltipContent>
                </Tooltip>
            )}
            {overlay}
        </FollowScrollContext>
    );
}

/**
 * A live log that keeps its end in view as content grows and scrolls to the end
 * whenever `followTrigger` changes. Away from the end it offers a
 * scroll-to-bottom button, and a shade fades in once a `data-follow-sticky`
 * descendant sticks to the top. `overlay` renders over the log; it and
 * `children` reach `useFollowScroll`.
 */
export function FollowScroll(props: FollowScrollProps) {
    const reduceMotion = usePrefersReducedMotion();

    return (
        <StickToBottom
            initial="instant"
            resize={reduceMotion ? "instant" : "smooth"}
            role="log"
            aria-live="polite"
            className="relative flex min-h-0 flex-1 flex-col"
        >
            <FollowScrollContent {...props} />
        </StickToBottom>
    );
}
