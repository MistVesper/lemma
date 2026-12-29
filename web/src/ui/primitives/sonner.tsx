import CircleCheckIcon from "lucide-react/icons/circle-check";
import CircleAlertIcon from "lucide-react/icons/circle-exclamation-point";
import InfoIcon from "lucide-react/icons/info";
import TriangleAlertIcon from "lucide-react/icons/triangle-exclamation-point";
import { Toaster as Sonner, toast } from "sonner";
import type { ToasterProps } from "sonner";

import { Spinner } from "@/ui/primitives/spinner";

/**
 * Toast host in the bottom right corner; the app passes the resolved `theme`.
 * Toasts fit their message up to 32rem and wrap longer ones. At 600px and below
 * the host spans its side offsets, because Sonner's own full width overflows
 * them, and centers its toasts.
 */
function Toaster(props: ToasterProps) {
    return (
        <Sonner
            position="bottom-right"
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
                    toast: "right-0! w-fit! max-w-full! justify-center gap-2! rounded-lg! border! bg-surface-high! py-1.5! pr-3! pl-3! text-center font-sans text-body! text-text! shadow-overlay! has-[[data-button]]:pr-1.5! max-[600px]:inset-x-0! max-[600px]:mx-auto!",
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

// oxlint-disable-next-line react/only-export-components -- sonner.tsx is the sole sonner wrapper exposing both Toaster and toast
export { Toaster, toast };
