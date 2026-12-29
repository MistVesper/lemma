import { Checkbox as CheckboxPrimitive } from "@base-ui/react/checkbox";
import CheckIcon from "lucide-react/icons/check";

import { cn } from "@/ui/lib/cn";

function Checkbox({ className, ...props }: CheckboxPrimitive.Root.Props) {
    return (
        <CheckboxPrimitive.Root
            data-slot="checkbox"
            className={cn(
                "peer relative flex size-4 shrink-0 items-center justify-center rounded-sm border border-outline bg-fill transition-colors after:absolute after:-inset-x-3 after:-inset-y-2 hover:bg-hover focus-visible:bg-hover focus-visible:outline-hidden active:bg-selected disabled:cursor-not-allowed disabled:opacity-50 aria-invalid:border-danger aria-invalid:aria-checked:border-primary contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid data-checked:border-primary data-checked:bg-primary data-checked:text-on-primary data-checked:hover:bg-primary/88 data-checked:focus-visible:bg-primary/88",
                className,
            )}
            {...props}
        >
            <CheckboxPrimitive.Indicator
                data-slot="checkbox-indicator"
                className="grid place-content-center text-current transition-none [&>svg]:size-3.5"
            >
                <CheckIcon />
            </CheckboxPrimitive.Indicator>
        </CheckboxPrimitive.Root>
    );
}

export { Checkbox };
