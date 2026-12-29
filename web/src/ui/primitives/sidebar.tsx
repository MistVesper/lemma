import PanelLeftIcon from "lucide-react/icons/panel-left";
import * as React from "react";

import { useIsMobile } from "@/ui/hooks/useIsMobile";
import { SidebarContext, useSidebar } from "@/ui/hooks/useSidebar";
import type { SidebarState } from "@/ui/hooks/useSidebar";
import { cn } from "@/ui/lib/cn";
import { isShortcutIgnored } from "@/ui/lib/shortcut";
import { Button } from "@/ui/primitives/button";
import { ScrollArea } from "@/ui/primitives/scroll-area";
import {
    Sheet,
    SheetContent,
    SheetHeader,
    SheetTitle,
} from "@/ui/primitives/sheet";

const SIDEBAR_WIDTH_MOBILE = "18rem";
const SIDEBAR_KEYBOARD_SHORTCUT = "b";

function SidebarProvider({
    open,
    onOpenChange: setOpen,
    className,
    style,
    children,
    ...props
}: React.ComponentProps<"div"> & {
    open: boolean;
    onOpenChange: (open: boolean) => void;
}) {
    const isMobile = useIsMobile();
    const [openMobile, setOpenMobile] = React.useState(false);
    const toggleSidebar = React.useCallback(() => {
        if (isMobile) {
            setOpenMobile((current) => !current);
        } else {
            setOpen(!open);
        }
    }, [isMobile, open, setOpen]);

    React.useEffect(() => {
        const handleKeyDown = (event: KeyboardEvent) => {
            if (
                !isShortcutIgnored(event) &&
                event.key.toLowerCase() === SIDEBAR_KEYBOARD_SHORTCUT &&
                (event.metaKey || event.ctrlKey) &&
                !event.altKey &&
                !event.shiftKey
            ) {
                event.preventDefault();
                toggleSidebar();
            }
        };

        window.addEventListener("keydown", handleKeyDown);
        return () => window.removeEventListener("keydown", handleKeyDown);
    }, [toggleSidebar]);

    const state = open ? "expanded" : "collapsed";

    const contextValue = React.useMemo<SidebarState>(
        () => ({
            state,
            open,
            setOpen,
            isMobile,
            openMobile,
            setOpenMobile,
            toggleSidebar,
        }),
        [state, open, setOpen, isMobile, openMobile, toggleSidebar],
    );

    return (
        <SidebarContext.Provider value={contextValue}>
            <div
                data-slot="sidebar-wrapper"
                style={{
                    "--sidebar-width": "var(--sidebar-width-default)",
                    ...style,
                }}
                className={cn(
                    "group/sidebar-wrapper flex w-full has-data-[variant=inset]:bg-surface-low",
                    className,
                )}
                {...props}
            >
                {children}
            </div>
        </SidebarContext.Provider>
    );
}

/** `label` titles the sheet the sidebar becomes on mobile. */
function Sidebar({
    label,
    className,
    children,
    dir,
    ...props
}: React.ComponentProps<"div"> & { label: string }) {
    const { isMobile, state, openMobile, setOpenMobile } = useSidebar();

    if (isMobile) {
        return (
            <Sheet
                open={openMobile}
                onOpenChange={setOpenMobile}
                {...props}
            >
                <SheetContent
                    dir={dir}
                    data-sidebar="sidebar"
                    data-slot="sidebar"
                    data-mobile="true"
                    className="inset-y-0 h-auto w-(--sidebar-width) bg-surface-low p-0 pt-(--titlebar-safe-top,0px) text-text"
                    style={{ "--sidebar-width": SIDEBAR_WIDTH_MOBILE }}
                >
                    <SheetHeader className="sr-only">
                        <SheetTitle>{label}</SheetTitle>
                    </SheetHeader>
                    <div className="flex size-full flex-col">{children}</div>
                </SheetContent>
            </Sheet>
        );
    }

    return (
        <div
            className="group peer hidden text-text md:block"
            data-state={state}
            data-collapsible={state === "collapsed" ? "offcanvas" : ""}
            data-variant="sidebar"
            data-side="left"
            data-slot="sidebar"
        >
            <div
                data-slot="sidebar-gap"
                className="relative w-(--sidebar-width) bg-transparent transition-[width] duration-slow ease-enter group-data-[collapsible=offcanvas]:w-0 motion-reduce:transition-none"
            />
            <div
                data-slot="sidebar-container"
                data-side="left"
                className={cn(
                    "fixed inset-y-0 left-0 z-10 hidden w-(--sidebar-width) border-r border-border [transition:var(--sidebar-show)] group-data-[collapsible=offcanvas]:invisible group-data-[collapsible=offcanvas]:-translate-x-4 group-data-[collapsible=offcanvas]:opacity-0 group-data-[collapsible=offcanvas]:[transition:var(--sidebar-hide)] motion-reduce:transition-none md:flex",
                    className,
                )}
                {...props}
            >
                <div
                    data-sidebar="sidebar"
                    data-slot="sidebar-inner"
                    className="flex size-full flex-col bg-surface-low pt-(--titlebar-safe-top,0px)"
                >
                    {children}
                </div>
            </div>
        </div>
    );
}

function SidebarTrigger({
    className,
    onClick,
    ...props
}: React.ComponentProps<typeof Button> & { "aria-label": string }) {
    const { toggleSidebar } = useSidebar();

    return (
        <Button
            data-sidebar="trigger"
            data-slot="sidebar-trigger"
            variant="ghost"
            size="icon-sm"
            className={cn(className)}
            onClick={(event) => {
                onClick?.(event);
                toggleSidebar();
            }}
            {...props}
        >
            <PanelLeftIcon />
        </Button>
    );
}

function SidebarInset({ className, ...props }: React.ComponentProps<"main">) {
    return (
        <main
            data-slot="sidebar-inset"
            className={cn(
                "relative flex w-full min-w-0 flex-1 flex-col bg-canvas pt-(--titlebar-safe-top,0px)",
                className,
            )}
            {...props}
        />
    );
}

function SidebarHeader({ className, ...props }: React.ComponentProps<"div">) {
    return (
        <div
            data-slot="sidebar-header"
            data-sidebar="header"
            className={cn(
                "flex flex-col gap-1.5 px-2.5 pt-2.5 pb-1.5",
                className,
            )}
            {...props}
        />
    );
}

/** The end of the sidebar, set off by a hairline. */
function SidebarFooter({
    className,
    children,
    ...props
}: React.ComponentProps<"div">) {
    return (
        <div
            data-slot="sidebar-footer"
            data-sidebar="footer"
            className={cn("px-2.5 py-2", className)}
            {...props}
        >
            <div className="border-t border-border pt-2">{children}</div>
        </div>
    );
}

/** The part of the sidebar between header and footer, which scrolls. */
function SidebarContent({ children }: { children: React.ReactNode }) {
    return (
        <ScrollArea
            fade
            data-slot="sidebar-content"
            data-sidebar="content"
            className="flex-1"
        >
            <div className="flex flex-col px-0.5">{children}</div>
        </ScrollArea>
    );
}

export {
    Sidebar,
    SidebarContent,
    SidebarFooter,
    SidebarHeader,
    SidebarInset,
    SidebarProvider,
    SidebarTrigger,
};
