import XIcon from "lucide-react/icons/x";
import {
    createContext,
    useContext,
    useEffect,
    useId,
    useLayoutEffect,
    useRef,
    useState,
} from "react";
import type { ReactNode, RefObject } from "react";

import { cn } from "@/ui/lib/cn";
import { Badge } from "@/ui/primitives/badge";

import { IconButton } from "./IconButton";

const DrawerHeadingContext = createContext<string | undefined>(undefined);

/**
 * A main column with a 480px drawer that slides in from the right while
 * `drawer` is set and slides out with its last content. A layout at least 64rem
 * wide pads the column to stay beside the drawer; in a narrower one the drawer
 * covers the column over a scrim and makes it inert. The open drawer takes
 * focus and returns it on close; Escape or a scrim click calls `onClose`.
 */
export function DrawerLayout({
    drawer,
    drawerId,
    onClose,
    children,
}: {
    drawer: ReactNode | undefined;
    drawerId: string;
    onClose: () => void;
    children: ReactNode;
}) {
    const headingId = useId();
    const layoutRef = useRef<HTMLDivElement>(null);
    const drawerRef = useRef<HTMLElement>(null);
    const open = drawer !== undefined;
    const covered = useCoveringDrawer(open, layoutRef, drawerRef);
    const shown = useLastDrawer(drawer, drawerRef);

    useEffect(() => {
        if (!open) {
            return;
        }
        const restoreTarget = document.activeElement;
        drawerRef.current?.focus({ preventScroll: true });
        return () => {
            if (
                restoreTarget instanceof HTMLElement &&
                restoreTarget.isConnected
            ) {
                restoreTarget.focus({ preventScroll: true });
            }
        };
    }, [open]);

    useEffect(() => {
        if (!open) {
            return;
        }
        const handleKeyDown = (event: KeyboardEvent) => {
            if (event.key === "Escape" && !event.defaultPrevented) {
                event.stopPropagation();
                onClose();
            }
        };
        window.addEventListener("keydown", handleKeyDown);
        return () => window.removeEventListener("keydown", handleKeyDown);
    }, [open, onClose]);

    return (
        <div
            ref={layoutRef}
            className="@container relative flex min-h-0 flex-1 flex-col overflow-hidden bg-canvas"
        >
            <div
                inert={covered}
                className={cn(
                    "flex min-h-0 flex-1 flex-col transition-[padding] duration-slow ease-enter motion-reduce:transition-none",
                    open && "@5xl:pr-120",
                )}
            >
                {children}
            </div>
            {shown !== undefined && (
                <>
                    <div
                        aria-hidden="true"
                        data-slot="drawer-scrim"
                        onClick={onClose}
                        className={cn(
                            "absolute inset-0 z-20 bg-scrim transition-opacity duration-fast ease-enter motion-reduce:transition-none @5xl:hidden starting:opacity-0",
                            !open && "pointer-events-none opacity-0",
                        )}
                    />
                    <DrawerHeadingContext value={headingId}>
                        <aside
                            id={drawerId}
                            ref={drawerRef}
                            tabIndex={-1}
                            aria-labelledby={headingId}
                            inert={!open}
                            className={cn(
                                "absolute inset-y-0 right-0 z-30 flex w-full flex-col border-l border-border bg-surface shadow-overlay transition-[translate,opacity] duration-slow ease-enter outline-none motion-reduce:transition-none @5xl:w-120 starting:translate-x-full starting:opacity-0",
                                !open && "translate-x-full opacity-0",
                            )}
                        >
                            {shown}
                        </aside>
                    </DrawerHeadingContext>
                </>
            )}
        </div>
    );
}

/** Whether the open drawer spans the layout, which its container query decides. */
function useCoveringDrawer(
    open: boolean,
    layoutRef: RefObject<HTMLElement | null>,
    drawerRef: RefObject<HTMLElement | null>,
): boolean {
    const [covering, setCovering] = useState(false);

    useLayoutEffect(() => {
        const layout = layoutRef.current;
        const drawer = drawerRef.current;
        if (!open || layout === null || drawer === null) {
            return;
        }
        const measure = () =>
            setCovering(drawer.offsetWidth >= layout.clientWidth);
        measure();
        const observer = new ResizeObserver(measure);
        observer.observe(layout);
        return () => observer.disconnect();
    }, [open, layoutRef, drawerRef]);

    return open && covering;
}

/**
 * The drawer to render: `drawer`, or after it is gone its last content until
 * the exit transition of the element in `drawerRef` ends.
 */
function useLastDrawer(
    drawer: ReactNode | undefined,
    drawerRef: RefObject<HTMLElement | null>,
): ReactNode | undefined {
    const [shown, setShown] = useState(drawer);
    const open = drawer !== undefined;
    if (open && drawer !== shown) {
        setShown(drawer);
    }

    useLayoutEffect(() => {
        if (open) {
            return;
        }
        const transitions = drawerRef.current?.getAnimations() ?? [];
        if (transitions.length === 0) {
            setShown(undefined);
            return;
        }
        let closing = true;
        const removeAfterExit = async () => {
            await Promise.allSettled(
                transitions.map(({ finished }) => finished),
            );
            if (closing) {
                setShown(undefined);
            }
        };
        void removeAfterExit();
        return () => {
            closing = false;
        };
    }, [open, drawerRef]);

    return shown;
}

/**
 * The 52px header of a `DrawerLayout` drawer: an optional `verb` badge, the
 * `title` heading that names the drawer, `children` after it, and `meta` beside
 * the close button at the end.
 */
export function DrawerHeader({
    verb,
    title,
    meta,
    closeLabel,
    onClose,
    children,
}: {
    verb?: string | undefined;
    title: ReactNode;
    meta?: ReactNode;
    closeLabel: string;
    onClose: () => void;
    children?: ReactNode;
}) {
    const headingId = useContext(DrawerHeadingContext);

    return (
        <header className="flex h-13 shrink-0 items-center gap-2 border-b border-border px-4">
            {verb !== undefined && <Badge className="shrink-0">{verb}</Badge>}
            <h2
                id={headingId}
                className="min-w-0 truncate text-body font-medium text-text"
            >
                {title}
            </h2>
            {children}
            <div className="ml-auto flex shrink-0 items-center gap-2">
                {meta !== undefined && (
                    <span className="text-caption text-text-tertiary tabular-nums">
                        {meta}
                    </span>
                )}
                <IconButton
                    label={closeLabel}
                    onClick={onClose}
                >
                    <XIcon />
                </IconButton>
            </div>
        </header>
    );
}
