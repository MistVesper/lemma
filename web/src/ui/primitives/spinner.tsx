import LoaderCircleIcon from "lucide-react/icons/loader-circle";
import type { ComponentProps } from "react";

import { cn } from "@/ui/lib/cn";

/** Decorative turning circle; the pending state also needs text or `aria-busy`. */
function Spinner({
    className,
    ...props
}: ComponentProps<typeof LoaderCircleIcon>) {
    return (
        <LoaderCircleIcon
            aria-hidden="true"
            data-slot="spinner"
            className={cn("animate-spin", className)}
            {...props}
        />
    );
}

export { Spinner };
