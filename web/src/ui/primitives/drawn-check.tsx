import { cn } from "@/ui/lib/cn";

/** Decorative check mark whose stroke draws itself each time it mounts. */
function DrawnCheck({ className }: { className?: string | undefined }) {
    return (
        <svg
            aria-hidden="true"
            data-slot="drawn-check"
            viewBox="0 0 24 24"
            className={cn(
                "shrink-0 fill-none stroke-current stroke-[1.75] [stroke-linecap:round] [stroke-linejoin:round]",
                className,
            )}
        >
            <path
                className="animate-draw"
                d="m4 12 5 5L20 6"
                pathLength={1}
            />
        </svg>
    );
}

export { DrawnCheck };
