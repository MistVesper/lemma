import { useId } from "react";

import { Spinner } from "@/ui/primitives/spinner";

/**
 * Button over the whole input area of a `ComposerFrame`, passed as its
 * `overlay`. A pill in the place of the send button shows `label`, and `hint`
 * stands before it; while `busy`, the pill turns neutral with a spinner and the
 * button takes no clicks.
 */
export function ComposerOverlay({
    hint,
    label,
    busy,
    onClick,
}: {
    hint?: string | undefined;
    label: string;
    busy: boolean;
    onClick: () => void;
}) {
    const labelId = useId();
    const hintId = useId();
    const shownHint = busy ? undefined : hint;

    return (
        <button
            type="button"
            data-slot="composer-overlay"
            aria-labelledby={labelId}
            aria-describedby={shownHint === undefined ? undefined : hintId}
            aria-busy={busy}
            disabled={busy}
            onClick={onClick}
            className="group/overlay absolute inset-0 flex cursor-pointer items-end justify-end gap-2 p-2.5 focus-visible:outline-hidden disabled:cursor-progress contrast-more:focus-visible:outline-2 contrast-more:focus-visible:-outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid forced-colors:focus-visible:-outline-offset-2"
        >
            {shownHint !== undefined && (
                <span
                    id={hintId}
                    className="flex h-7 items-center text-caption text-text-secondary"
                >
                    {shownHint}
                </span>
            )}
            {busy ? (
                <span
                    id={labelId}
                    className="inline-flex h-7 items-center gap-1.5 rounded-full bg-fill px-3 text-small text-text"
                >
                    <Spinner className="size-3" />
                    {label}
                </span>
            ) : (
                <span
                    id={labelId}
                    className="inline-flex h-7 items-center gap-1.5 rounded-full bg-primary px-3 text-small font-medium text-on-primary shadow-raised transition-opacity duration-fast ease-enter group-hover/overlay:opacity-90 group-focus-visible/overlay:opacity-90 motion-reduce:transition-none"
                >
                    {label}
                </span>
            )}
        </button>
    );
}
