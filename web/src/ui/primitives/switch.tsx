import { Switch as SwitchPrimitive } from "@base-ui/react/switch";

import { cn } from "@/ui/lib/cn";

function Switch({ className, ...props }: SwitchPrimitive.Root.Props) {
    return (
        <SwitchPrimitive.Root
            data-slot="switch"
            className={cn(
                "peer group/switch relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-[background-color,border-color] duration-fast ease-enter after:absolute after:-inset-x-3 after:-inset-y-2 focus-visible:outline-hidden aria-invalid:border-danger contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid data-checked:bg-primary data-checked:not-aria-invalid:border-transparent data-checked:hover:bg-primary/88 data-checked:focus-visible:bg-primary/88 data-unchecked:bg-fill data-unchecked:not-aria-invalid:border-outline data-unchecked:hover:bg-hover data-unchecked:focus-visible:bg-hover data-disabled:cursor-not-allowed data-disabled:opacity-50",
                className,
            )}
            {...props}
        >
            <SwitchPrimitive.Thumb
                data-slot="switch-thumb"
                className="pointer-events-none block size-4 rounded-full border border-transparent [transition:translate_var(--motion-duration-slow)_var(--motion-easing-enter),width_var(--motion-duration-fast)_var(--motion-easing-enter)] group-active/switch:group-not-data-disabled/switch:w-4.75 group-data-checked/switch:translate-x-4.5 group-data-checked/switch:bg-on-primary group-active/switch:group-data-checked/switch:group-not-data-disabled/switch:translate-x-3.75 group-data-unchecked/switch:translate-x-0 group-data-unchecked/switch:bg-text-tertiary motion-reduce:transition-none"
            />
        </SwitchPrimitive.Root>
    );
}

export { Switch };
