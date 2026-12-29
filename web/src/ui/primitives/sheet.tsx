import { Dialog as SheetPrimitive } from "@base-ui/react/dialog";
import * as React from "react";

import { trackScrim } from "@/ui/hooks/useScrimOpen";
import { cn } from "@/ui/lib/cn";

function Sheet({ ...props }: SheetPrimitive.Root.Props) {
    return (
        <SheetPrimitive.Root
            data-slot="sheet"
            {...props}
        />
    );
}

function SheetPortal({ ...props }: SheetPrimitive.Portal.Props) {
    return (
        <SheetPrimitive.Portal
            data-slot="sheet-portal"
            {...props}
        />
    );
}

function SheetOverlay({ className, ...props }: SheetPrimitive.Backdrop.Props) {
    return (
        <SheetPrimitive.Backdrop
            ref={trackScrim}
            data-slot="sheet-overlay"
            className={cn(
                "fixed inset-0 z-50 bg-scrim transition-opacity duration-slow ease-enter data-ending-style:opacity-0 data-ending-style:duration-base data-ending-style:ease-exit data-starting-style:opacity-0",
                className,
            )}
            {...props}
        />
    );
}

function SheetContent({
    className,
    children,
    ...props
}: SheetPrimitive.Popup.Props) {
    return (
        <SheetPortal>
            <SheetOverlay />
            <SheetPrimitive.Popup
                data-slot="sheet-content"
                data-side="left"
                className={cn(
                    "fixed inset-y-0 left-0 z-50 flex h-full w-3/4 flex-col gap-4 rounded-r-lg border border-border bg-surface bg-clip-padding text-body text-text shadow-modal transition-[transform,opacity] duration-slow ease-enter data-ending-style:-translate-x-10 data-ending-style:opacity-0 data-ending-style:duration-base data-ending-style:ease-exit data-starting-style:-translate-x-10 data-starting-style:opacity-0 motion-reduce:transition-opacity sm:max-w-sm",
                    className,
                )}
                {...props}
            >
                {children}
            </SheetPrimitive.Popup>
        </SheetPortal>
    );
}

function SheetHeader({ className, ...props }: React.ComponentProps<"div">) {
    return (
        <div
            data-slot="sheet-header"
            className={cn("flex flex-col gap-0.5 p-4", className)}
            {...props}
        />
    );
}

function SheetTitle({ className, ...props }: SheetPrimitive.Title.Props) {
    return (
        <SheetPrimitive.Title
            data-slot="sheet-title"
            className={cn("text-title text-text", className)}
            {...props}
        />
    );
}

export { Sheet, SheetContent, SheetHeader, SheetTitle };
