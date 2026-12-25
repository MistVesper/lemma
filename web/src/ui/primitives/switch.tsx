import { Switch as SwitchPrimitive } from "@base-ui/react/switch";

import { cn } from "@/ui/lib/cn";

function Switch({ className, ...props }: SwitchPrimitive.Root.Props) {
    return (
        <SwitchPrimitive.Root
            data-slot="switch"
            className={cn(
                "peer group/switch relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-all outline-none after:absolute after:-inset-x-3 after:-inset-y-2 focus-visible:ring-3 focus-visible:ring-brand/50 aria-invalid:ring-3 aria-invalid:ring-danger/25 data-checked:bg-primary data-unchecked:bg-fill data-unchecked:inset-ring data-unchecked:inset-ring-outline data-disabled:cursor-not-allowed data-disabled:opacity-50",
                className,
            )}
            {...props}
        >
            <SwitchPrimitive.Thumb
                data-slot="switch-thumb"
                className="pointer-events-none block size-4 rounded-full ring-0 transition-transform group-data-checked/switch:translate-x-5 group-data-checked/switch:bg-on-primary group-data-unchecked/switch:translate-x-0 group-data-unchecked/switch:border group-data-unchecked/switch:border-outline group-data-unchecked/switch:bg-surface motion-reduce:transition-none"
            />
        </SwitchPrimitive.Root>
    );
}

export { Switch };
