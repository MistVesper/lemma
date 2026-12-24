import { useState } from "react";
import { useTranslation } from "react-i18next";

import {
    setSessionDirectories,
    useSessionDirectories,
} from "@/features/session";
import { showFailureToast } from "@/store/failure-toast";
import { PickerTrigger, Tooltip, TooltipContent, TooltipTrigger } from "@/ui";

import { directoriesLabel } from "../directories-label";
import { DirectoryDialog } from "./DirectoryDialog";

interface SessionDirectoryBadgeProps {
    sessionId: string;
    /** Whether this client may change the session and no turn runs in it. */
    editable: boolean;
}

/**
 * Names the directories bound to an open session, once it is listed; it shows
 * their paths on hover and opens the dialog that lists and changes them.
 */
export function SessionDirectoryBadge({
    sessionId,
    editable,
}: SessionDirectoryBadgeProps) {
    const { t } = useTranslation();
    const directories = useSessionDirectories(sessionId);
    const [open, setOpen] = useState(false);
    const [saving, setSaving] = useState(false);

    if (directories === undefined) {
        return null;
    }

    const save = async (next: string[]) => {
        setSaving(true);
        try {
            await setSessionDirectories(sessionId, next);
            setOpen(false);
        } catch (error) {
            showFailureToast(error, t);
        }
        setSaving(false);
    };

    return (
        <>
            <Tooltip>
                <TooltipTrigger
                    render={
                        <PickerTrigger
                            label={directoriesLabel(directories, t)}
                            aria-haspopup="dialog"
                            onClick={() => setOpen(true)}
                        />
                    }
                />
                <TooltipContent>
                    <div className="flex flex-col">
                        <span>{t("session.directories")}</span>
                        {directories.map((directory) => (
                            <span
                                key={directory}
                                className="font-mono wrap-anywhere"
                            >
                                {directory}
                            </span>
                        ))}
                    </div>
                </TooltipContent>
            </Tooltip>
            {open && (
                <DirectoryDialog
                    directories={directories}
                    editable={editable}
                    saving={saving}
                    onSave={(next) => void save(next)}
                    onClose={() => setOpen(false)}
                />
            )}
        </>
    );
}
