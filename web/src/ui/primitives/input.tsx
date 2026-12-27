import { Input as InputPrimitive } from "@base-ui/react/input";
import * as React from "react";

import { cn } from "@/ui/lib/cn";

function Input({ className, type, ...props }: React.ComponentProps<"input">) {
    return (
        <InputPrimitive
            type={type}
            data-slot="input"
            className={cn(
                "h-8 w-full min-w-0 rounded-lg border border-transparent bg-fill px-2.5 py-1 text-body text-text transition-colors file:inline-flex file:h-6 file:border-0 file:bg-transparent file:text-body file:font-medium file:text-text placeholder:text-text-tertiary hover:bg-hover focus:bg-hover focus-visible:outline-hidden disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-50 aria-invalid:border-danger contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid",
                className,
            )}
            {...props}
        />
    );
}

export { Input };
