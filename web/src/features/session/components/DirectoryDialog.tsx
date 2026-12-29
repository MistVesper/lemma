import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/ui/primitives/button";
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from "@/ui/primitives/dialog";
import { ScrollArea } from "@/ui/primitives/scroll-area";
import { Skeleton } from "@/ui/primitives/skeleton";

import { useWorkspaces } from "../useWorkspaces";
import { BoundDirectories } from "./BoundDirectories";
import { DirectoryBrowser } from "./DirectoryBrowser";
import { WorkspaceSection } from "./WorkspaceSection";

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
 * The directories bound to a session, with their removal, the workspaces of the
 * engine, and a browser of its host to add more. Creating or deleting a
 * workspace applies at once; the bound directories change on save.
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
    const { workspaces, loadState, refresh } = useWorkspaces();
    const loading = loadState.status === "loading";
    const shown = editable ? draft : directories;
    const changed =
        draft.length !== directories.length ||
        draft.some((directory) => !directories.includes(directory));

    useEffect(() => {
        void refresh();
    }, [refresh]);

    const add = (directory: string) =>
        setDraft((current) =>
            current.includes(directory) ? current : [...current, directory],
        );
    const remove = (directory: string) =>
        setDraft((current) => current.filter((kept) => kept !== directory));

    return (
        <Dialog
            open
            onOpenChange={onClose}
        >
            <DialogContent
                size={editable ? "xl" : "lg"}
                closeLabel={t("common.close")}
            >
                <DialogHeader>
                    <DialogTitle>{t("session.directories")}</DialogTitle>
                </DialogHeader>
                <ScrollArea
                    fade
                    className="-mx-4"
                >
                    <div className="flex flex-col gap-4 px-4">
                        {loading && shown.length > 0 ? (
                            <output aria-label={t("common.loading")}>
                                <Skeleton className="h-8 w-full" />
                            </output>
                        ) : (
                            <BoundDirectories
                                directories={shown}
                                workspaces={workspaces}
                                editable={editable}
                                onRemove={remove}
                            />
                        )}
                        {editable && (
                            <>
                                <WorkspaceSection
                                    workspaces={workspaces}
                                    loadState={loadState}
                                    selected={draft}
                                    onRetry={() => void refresh()}
                                    onAdd={add}
                                    onRemove={remove}
                                />
                                <DirectoryBrowser
                                    selected={draft}
                                    onAdd={add}
                                />
                            </>
                        )}
                    </div>
                </ScrollArea>
                {editable && (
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
                )}
            </DialogContent>
        </Dialog>
    );
}
