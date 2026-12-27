import { useTranslation } from "react-i18next";

import { LoaderCircleIcon, StatusDot } from "@/ui";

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
            className="group absolute inset-0 flex cursor-pointer items-start justify-end p-2 focus-visible:outline-hidden disabled:cursor-progress contrast-more:focus-visible:outline-2 contrast-more:focus-visible:-outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid"
        >
            <span className="flex items-center gap-2 rounded-full border border-outline bg-surface-high px-2.5 py-1 text-caption text-text-secondary shadow-raised transition-colors duration-fast ease-enter group-hover:bg-hover group-hover:text-text group-focus-visible:bg-hover group-focus-visible:text-text motion-reduce:transition-none">
                {takingControl ? (
                    <span
                        aria-hidden="true"
                        className="animate-spin"
                    >
                        <LoaderCircleIcon className="size-3" />
                    </span>
                ) : (
                    <StatusDot tone="off" />
                )}
                {takingControl
                    ? t("session.takingControl")
                    : t("session.observingHint")}
            </span>
        </button>
    );
}
