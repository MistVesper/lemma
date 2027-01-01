import { Dialog as DialogPrimitive } from "@base-ui/react/dialog";
import XIcon from "lucide-react/icons/x";
import * as React from "react";

import { trackScrim } from "@/ui/hooks/useScrimOpen";
import { cn } from "@/ui/lib/cn";
import { Button } from "@/ui/primitives/button";
import { ScrollArea } from "@/ui/primitives/scroll-area";

function Dialog({ ...props }: DialogPrimitive.Root.Props) {
    return (
        <DialogPrimitive.Root
            data-slot="dialog"
            {...props}
        />
    );
}

function DialogPortal({ ...props }: DialogPrimitive.Portal.Props) {
    return (
        <DialogPrimitive.Portal
            data-slot="dialog-portal"
            {...props}
        />
    );
}

function DialogClose({ ...props }: DialogPrimitive.Close.Props) {
    return (
        <DialogPrimitive.Close
            data-slot="dialog-close"
            {...props}
        />
    );
}

function DialogOverlay({
    className,
    ...props
}: DialogPrimitive.Backdrop.Props) {
    return (
        <DialogPrimitive.Backdrop
            ref={trackScrim}
            data-slot="dialog-overlay"
            className={cn(
                "fixed inset-0 isolate z-50 bg-scrim transition-opacity duration-base ease-enter data-ending-style:opacity-0 data-ending-style:duration-fast data-starting-style:opacity-0 motion-reduce:transition-none",
                className,
            )}
            {...props}
        />
    );
}

/**
 * `closeLabel` names the corner close button; without it the dialog has none.
 * The dialog centers below the desktop titlebar and scrolls when the window is
 * too short for it. `xl` keeps one height and leaves padding and scrolling to
 * its only child, an `EditorDialogLayout`.
 */
function DialogContent({
    className,
    children,
    closeLabel,
    size = "default",
    ...props
}: DialogPrimitive.Popup.Props & {
    closeLabel?: string;
    size?: "default" | "lg" | "xl";
}) {
    return (
        <DialogPortal>
            <DialogOverlay />
            <DialogPrimitive.Popup
                data-slot="dialog-content"
                data-size={size}
                className={cn(
                    "fixed top-[calc(50%+var(--titlebar-safe-top,0px)/2)] left-1/2 z-50 grid max-h-[calc(100dvh-var(--titlebar-safe-top,0px)-2rem)] w-full max-w-[calc(100%-2rem)] -translate-x-1/2 -translate-y-1/2 gap-4 overflow-y-auto rounded-xl border border-outline bg-surface p-4 text-body text-text shadow-modal transition-[opacity,scale] duration-base ease-enter outline-none data-ending-style:scale-97 data-ending-style:opacity-0 data-ending-style:duration-fast data-starting-style:scale-97 data-starting-style:opacity-0 data-[size=xl]:h-160 data-[size=xl]:max-h-[calc(100dvh-var(--titlebar-safe-top,0px)-4rem)] data-[size=xl]:grid-rows-[minmax(0,1fr)] data-[size=xl]:overflow-hidden data-[size=xl]:p-0 motion-reduce:transition-none sm:data-[size=default]:max-w-100 sm:data-[size=lg]:max-w-120 sm:data-[size=xl]:max-w-[min(48.75rem,calc(100%-2rem))]",
                    className,
                )}
                {...props}
            >
                {children}
                {closeLabel !== undefined && (
                    <DialogPrimitive.Close
                        data-slot="dialog-close"
                        render={
                            <Button
                                variant="ghost"
                                className="absolute top-2 right-2"
                                size="icon-sm"
                                aria-label={closeLabel}
                            />
                        }
                    >
                        <XIcon />
                    </DialogPrimitive.Close>
                )}
            </DialogPrimitive.Popup>
        </DialogPortal>
    );
}

function DialogHeader({ className, ...props }: React.ComponentProps<"div">) {
    return (
        <div
            data-slot="dialog-header"
            className={cn("flex flex-col gap-2", className)}
            {...props}
        />
    );
}

function DialogBody({
    className,
    children,
    ...props
}: React.ComponentProps<"div">) {
    return (
        <ScrollArea
            fade
            className="-mx-4"
        >
            <div
                data-slot="dialog-body"
                className={cn("flex flex-col gap-4 px-4", className)}
                {...props}
            >
                {children}
            </div>
        </ScrollArea>
    );
}

function DialogFooter({ className, ...props }: React.ComponentProps<"div">) {
    return (
        <div
            data-slot="dialog-footer"
            className={cn(
                "flex flex-col-reverse gap-2 sm:flex-row sm:justify-end",
                className,
            )}
            {...props}
        />
    );
}

function DialogTitle({ className, ...props }: DialogPrimitive.Title.Props) {
    return (
        <DialogPrimitive.Title
            data-slot="dialog-title"
            className={cn("text-title", className)}
            {...props}
        />
    );
}

function DialogDescription({
    className,
    ...props
}: DialogPrimitive.Description.Props) {
    return (
        <DialogPrimitive.Description
            data-slot="dialog-description"
            className={cn(
                "text-small text-text-secondary *:[a]:underline *:[a]:underline-offset-3 *:[a]:hover:text-text",
                className,
            )}
            {...props}
        />
    );
}

export {
    Dialog,
    DialogBody,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
};
