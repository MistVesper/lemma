import { useTranslation } from "react-i18next";

import { LoaderCircleIcon } from "@/ui";

export interface ComposerLock {
    /** Whether this client has asked for control and awaits the answer. */
    takingControl: boolean;
    onTakeControl: () => void;
}

/**
 * Layer over the composer of a session this client does not control: a click
 * anywhere asks for control, and a pill at the top right, clear of the usage in
 * the footer, says so or shows that the request is on its way. It fills the
 * nearest positioned ancestor.
 */
export function ComposerLockOverlay({
    takingControl,
    onTakeControl,
}: ComposerLock) {
    const { t } = useTranslation();

    return (
        <button
            type="button"
            aria-busy={takingControl}
            disabled={takingControl}
            onClick={onTakeControl}
            className="absolute inset-0 flex cursor-pointer items-start justify-end p-2 outline-none focus-visible:ring-2 focus-visible:ring-brand/60 focus-visible:ring-inset disabled:cursor-progress"
        >
            <span className="flex items-center gap-1.5 rounded-full border border-border bg-surface px-2.5 py-1 text-caption text-muted-foreground shadow-raised">
                {takingControl ? (
                    <span
                        aria-hidden="true"
                        className="animate-spin"
                    >
                        <LoaderCircleIcon className="size-3" />
                    </span>
                ) : (
                    <span
                        aria-hidden="true"
                        className="size-1.5 rounded-full bg-subtle-foreground"
                    />
                )}
                {takingControl
                    ? t("session.takingControl")
                    : t("session.observingHint")}
            </span>
        </button>
    );
}
