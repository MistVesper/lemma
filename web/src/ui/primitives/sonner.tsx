import {
    CircleAlertIcon,
    CircleCheckIcon,
    InfoIcon,
    LoaderCircleIcon,
    TriangleAlertIcon,
} from "lucide-react";
import { Toaster as Sonner } from "sonner";
import type { ToasterProps } from "sonner";

/** Toast host at the top center; the app passes the resolved `theme`. */
function Toaster(props: ToasterProps) {
    return (
        <Sonner
            position="top-center"
            icons={{
                success: <CircleCheckIcon className="size-4" />,
                info: <InfoIcon className="size-4" />,
                warning: <TriangleAlertIcon className="size-4" />,
                error: <CircleAlertIcon className="size-4 text-destructive" />,
                loading: <LoaderCircleIcon className="size-4 animate-spin" />,
            }}
            style={{
                "--normal-bg": "var(--surface)",
                "--normal-text": "var(--foreground)",
                "--normal-border": "var(--border)",
                "--border-radius": "var(--radius-lg)",
            }}
            toastOptions={{
                classNames: {
                    toast: "inset-x-0! mx-auto! w-fit! max-w-full! justify-center gap-2! rounded-lg! border! bg-surface! py-1.5! pr-3! pl-3! text-center font-sans text-body! text-foreground! shadow-overlay! has-[[data-button]]:pr-1.5!",
                    content: "flex-none!",
                    title: "whitespace-pre-line!",
                    actionButton:
                        "ml-1! h-6! rounded-sm! bg-transparent! px-2! text-caption! font-medium! text-muted-foreground! transition-colors hover:bg-accent! hover:text-foreground!",
                },
            }}
            {...props}
        />
    );
}

export { Toaster };
