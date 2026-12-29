import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/ui/primitives/button";
import {
    Dialog,
    DialogBody,
    DialogClose,
    DialogContent,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from "@/ui/primitives/dialog";
import { Skeleton } from "@/ui/primitives/skeleton";

import { useWorkspaces } from "../useWorkspaces";
import { BoundDirectories } from "./BoundDirectories";
import { DirectoryBrowser } from "./DirectoryBrowser";
import { WorkspaceSection } from "./WorkspaceSection";

interface DirectoryDialogProps {
    open: boolean;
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
    open,
    directories,
    editable,
    saving,
    onSave,
    onClose,
}: DirectoryDialogProps) {
    const { t } = useTranslation();
    const [openState, setOpenState] = useState({ wasOpen: open, version: 0 });

    if (open !== openState.wasOpen) {
        setOpenState({
            wasOpen: open,
            version: open ? openState.version + 1 : openState.version,
        });
    }

    return (
        <Dialog
            open={open}
            onOpenChange={(nextOpen) => {
                if (!nextOpen) {
                    onClose();
                }
            }}
        >
            <DialogContent
                size={editable ? "xl" : "lg"}
                closeLabel={t("common.close")}
            >
                <DirectoryDialogContent
                    key={openState.version}
                    directories={directories}
                    editable={editable}
                    saving={saving}
                    onSave={(next) => {
                        if (open) {
                            onSave(next);
                        }
                    }}
                />
            </DialogContent>
        </Dialog>
    );
}

function DirectoryDialogContent({
    directories,
    editable,
    saving,
    onSave,
}: Pick<
    DirectoryDialogProps,
    "directories" | "editable" | "saving" | "onSave"
>) {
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
        <>
            <DialogHeader>
                <DialogTitle>{t("session.directories")}</DialogTitle>
            </DialogHeader>
            <DialogBody>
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
            </DialogBody>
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
        </>
    );
}
