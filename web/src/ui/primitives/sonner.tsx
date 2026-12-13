import { Toaster as Sonner } from "sonner";
import type { ToasterProps } from "sonner";

import { CircleAlertIcon } from "@/ui/icons/circle-alert";
import { CircleCheckIcon } from "@/ui/icons/circle-check";
import { InfoIcon } from "@/ui/icons/info";
import { LoaderCircleIcon } from "@/ui/icons/loader-circle";
import { TriangleAlertIcon } from "@/ui/icons/triangle-alert";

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
                loading: (
                    <LoaderCircleIcon
                        animate
                        className="size-4"
                    />
                ),
            }}
            style={{
                "--normal-bg": "var(--surface)",
                "--normal-text": "var(--foreground)",
                "--normal-border": "var(--border)",
                "--border-radius": "var(--radius-lg)",
            }}
            toastOptions={{
                classNames: {
                    toast: "inset-x-0! mx-auto! w-fit! max-w-full! justify-center rounded-lg! border! bg-surface! p-1! text-center font-sans text-body! text-foreground! shadow-overlay!",
                    content: "flex-none!",
                },
            }}
            {...props}
        />
    );
}

export { Toaster };
