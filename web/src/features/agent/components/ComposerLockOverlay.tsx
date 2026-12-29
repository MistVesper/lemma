import { useTranslation } from "react-i18next";

import { ComposerOverlay } from "@/ui/composites/ComposerOverlay";

export interface ComposerLock {
    /** Whether this client has asked for control and awaits the answer. */
    takingControl: boolean;
    onTakeControl: () => void;
}

/**
 * Layer over the composer of a session this client does not control: a click
 * anywhere asks for control, and its pill says so or shows that the request is
 * on its way.
 */
export function ComposerLockOverlay({
    takingControl,
    onTakeControl,
}: ComposerLock) {
    const { t } = useTranslation();

    return (
        <ComposerOverlay
            label={
                takingControl
                    ? t("session.takingControl")
                    : t("session.observingHint")
            }
            busy={takingControl}
            onClick={onTakeControl}
        />
    );
}
