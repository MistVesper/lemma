import { useState } from "react";
import { useTranslation } from "react-i18next";

import { showFailureToast } from "@/store/failure-toast";
import { PickerTrigger } from "@/ui/composites/PickerTrigger";
import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui/primitives/tooltip";

import { directoriesLabel } from "../directories-label";
import { lastPathSegment } from "../path-segment";
import { useSessionDirectories } from "../useSessionDirectories";
import { setSessionDirectories } from "../useSessions";
import { useShownPath } from "../useWorkspaces";
import { DirectoryDialog } from "./DirectoryDialog";

interface SessionDirectoryBadgeProps {
    sessionId: string;
    /** Whether this client may change the session and no turn runs in it. */
    editable: boolean;
}

/**
 * Names the directories bound to an open session, once it is listed; it lists
 * them on hover, a host directory by its path and a workspace by its name, and
 * opens the dialog that lists and changes them.
 */
export function SessionDirectoryBadge({
    sessionId,
    editable,
}: SessionDirectoryBadgeProps) {
    const { t } = useTranslation();
    const directories = useSessionDirectories(sessionId);
    const shownPath = useShownPath();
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
                                {shownPath(directory) ??
                                    lastPathSegment(directory)}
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
