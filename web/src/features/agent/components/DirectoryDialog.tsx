import { useState } from "react";
import { useTranslation } from "react-i18next";

import {
    Button,
    Dialog,
    DialogClose,
    DialogContent,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    XIcon,
} from "@/ui";

import { lastPathSegment } from "../path-segment";
import { DirectoryBrowser } from "./DirectoryBrowser";

interface DirectoryDialogProps {
    /** The bound directories; the dialog edits a copy until it is saved. */
    directories: string[];
    /** Whether the directories can change now; otherwise they are only listed. */
    editable: boolean;
    saving: boolean;
    onSave: (directories: string[]) => void;
    onClose: () => void;
}

/**
 * The directories bound to a session, with their removal and a browser of the
 * engine's host that adds more; none bound means the default workspace.
 */
export function DirectoryDialog({
    directories,
    editable,
    saving,
    onSave,
    onClose,
}: DirectoryDialogProps) {
    const { t } = useTranslation();
    const [draft, setDraft] = useState(directories);
    const shown = editable ? draft : directories;
    const changed =
        draft.length !== directories.length ||
        draft.some((directory) => !directories.includes(directory));

    return (
        <Dialog
            open
            onOpenChange={onClose}
        >
            <DialogContent
                size="lg"
                closeLabel={t("common.close")}
            >
                <DialogHeader>
                    <DialogTitle>{t("session.directories")}</DialogTitle>
                </DialogHeader>
                {shown.length === 0 ? (
                    <p className="text-small text-muted-foreground">
                        {t("sidebar.defaultWorkspace")}
                    </p>
                ) : (
                    <ul className="flex max-h-40 min-w-0 flex-col gap-1 overflow-y-auto">
                        {shown.map((directory) => (
                            <li
                                key={directory}
                                className="flex min-h-8 items-center gap-2 rounded-md bg-muted py-1 pr-1 pl-2.5"
                            >
                                <span className="min-w-0 flex-1 font-mono text-caption wrap-anywhere">
                                    {directory}
                                </span>
                                {editable && (
                                    <Button
                                        type="button"
                                        variant="ghost"
                                        size="icon-xs"
                                        aria-label={t(
                                            "session.removeDirectory",
                                            {
                                                name: lastPathSegment(
                                                    directory,
                                                ),
                                            },
                                        )}
                                        onClick={() =>
                                            setDraft(
                                                draft.filter(
                                                    (kept) =>
                                                        kept !== directory,
                                                ),
                                            )
                                        }
                                    >
                                        <XIcon />
                                    </Button>
                                )}
                            </li>
                        ))}
                    </ul>
                )}
                {editable && (
                    <>
                        <DirectoryBrowser
                            selected={draft}
                            onAdd={(directory) =>
                                setDraft([...draft, directory])
                            }
                        />
                        <DialogFooter>
                            {draft.length > 0 && (
                                <Button
                                    type="button"
                                    variant="ghost"
                                    className="sm:mr-auto"
                                    onClick={() => setDraft([])}
                                >
                                    {t("session.clearDirectories")}
                                </Button>
                            )}
                            <DialogClose render={<Button variant="outline" />}>
                                {t("common.cancel")}
                            </DialogClose>
                            <Button
                                type="button"
                                loading={saving}
                                disabled={!changed}
                                onClick={() => onSave(draft)}
                            >
                                {t("common.save")}
                            </Button>
                        </DialogFooter>
                    </>
                )}
            </DialogContent>
        </Dialog>
    );
}
