import {
    CircleAlertIcon,
    CircleCheckIcon,
    InfoIcon,
    TriangleAlertIcon,
} from "lucide-react";
import { Toaster as Sonner } from "sonner";
import type { ToasterProps } from "sonner";

import { Spinner } from "@/ui/primitives/spinner";

/**
 * Toast host at the top center; the app passes the resolved `theme`. Toasts fit
 * their message up to 32rem and wrap longer ones. At 600px and below the host
 * spans its side offsets, because Sonner's own full width overflows them.
 */
function Toaster(props: ToasterProps) {
    return (
        <Sonner
            position="top-center"
            className="max-[601px]:w-auto!"
            icons={{
                success: <CircleCheckIcon className="size-4" />,
                info: <InfoIcon className="size-4" />,
                warning: <TriangleAlertIcon className="size-4" />,
                error: <CircleAlertIcon className="size-4 text-danger" />,
                loading: <Spinner className="size-4" />,
            }}
            style={{
                "--normal-bg": "var(--surface-high)",
                "--normal-text": "var(--text)",
                "--normal-border": "var(--outline)",
                "--border-radius": "var(--radius-lg)",
                "--width": "min(32rem, calc(100vw - 2rem))",
            }}
            toastOptions={{
                classNames: {
                    toast: "inset-x-0! mx-auto! w-fit! max-w-full! justify-center gap-2! rounded-lg! border! bg-surface-high! py-1.5! pr-3! pl-3! text-center font-sans text-body! text-text! shadow-overlay! has-[[data-button]]:pr-1.5!",
                    content: "wrap-break-word!",
                    title: "whitespace-pre-line!",
                    actionButton:
                        "ml-1! h-6! rounded-sm! bg-transparent! px-2! text-caption! font-medium! text-text-secondary! transition-colors hover:bg-hover! hover:text-text!",
                },
            }}
            {...props}
        />
    );
}

export { Toaster };
