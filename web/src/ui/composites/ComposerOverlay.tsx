import { Spinner } from "@/ui/primitives/spinner";
import { StatusDot } from "@/ui/primitives/status-dot";

/**
 * Button over the whole input area of a `ComposerFrame`, passed as its
 * `overlay`; a pill at the top right shows `label`, with a spinner while
 * `busy`, when the button takes no clicks.
 */
export function ComposerOverlay({
    label,
    busy,
    onClick,
}: {
    label: string;
    busy: boolean;
    onClick: () => void;
}) {
    return (
        <button
            type="button"
            data-slot="composer-overlay"
            aria-busy={busy}
            disabled={busy}
            onClick={onClick}
            className="group/overlay absolute inset-0 flex cursor-pointer items-start justify-end p-2 focus-visible:outline-hidden disabled:cursor-progress contrast-more:focus-visible:outline-2 contrast-more:focus-visible:-outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid forced-colors:focus-visible:-outline-offset-2"
        >
            <span className="flex items-center gap-2 rounded-full border border-outline bg-surface-high px-2.5 py-1 text-caption text-text-secondary shadow-raised transition-colors duration-fast ease-enter group-hover/overlay:bg-hover group-hover/overlay:text-text group-focus-visible/overlay:bg-hover group-focus-visible/overlay:text-text motion-reduce:transition-none">
                {busy ? (
                    <Spinner className="size-3" />
                ) : (
                    <StatusDot tone="off" />
                )}
                {label}
            </span>
        </button>
    );
}
