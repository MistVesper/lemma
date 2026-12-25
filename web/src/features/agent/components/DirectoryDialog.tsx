import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { listWorkspaces } from "@/features/session";
import type { Workspace } from "@/gen/wire/Workspace";
import { LOADING_STATE, READY_STATE } from "@/store/loaded-hook";
import {
    Button,
    Dialog,
    DialogClose,
    DialogContent,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    Skeleton,
} from "@/ui";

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
    const [workspaces, setWorkspaces] = useState<Workspace[]>([]);
    const [loadState, setLoadState] = useState(LOADING_STATE);
    const loading = loadState.status === "loading";
    const shown = editable ? draft : directories;
    const changed =
        draft.length !== directories.length ||
        draft.some((directory) => !directories.includes(directory));

    useEffect(() => {
        if (!loading) {
            return;
        }
        const leaving = new AbortController();
        const load = async () => {
            try {
                setWorkspaces(await listWorkspaces(leaving.signal));
                setLoadState(READY_STATE);
            } catch (error) {
                if (!leaving.signal.aborted) {
                    setLoadState({ status: "error", error });
                }
            }
        };
        void load();
        return () => leaving.abort();
    }, [loading]);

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
                <div className="-mx-4 flex min-h-0 flex-col gap-4 overflow-y-auto px-4">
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
                                onRetry={() => setLoadState(LOADING_STATE)}
                                onAdd={add}
                                onRemove={remove}
                                onCreated={(created) => {
                                    setWorkspaces((current) =>
                                        withWorkspace(current, created),
                                    );
                                    add(created.path);
                                }}
                                onDeleted={({ name, path }) => {
                                    setWorkspaces((current) =>
                                        current.filter(
                                            (kept) => kept.name !== name,
                                        ),
                                    );
                                    remove(path);
                                }}
                            />
                            <DirectoryBrowser
                                selected={draft}
                                onAdd={add}
                            />
                        </>
                    )}
                </div>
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

/** `workspaces` with `created` at its place in the engine's order. */
function withWorkspace(
    workspaces: readonly Workspace[],
    created: Workspace,
): Workspace[] {
    const key = created.name.toLowerCase();
    const index = workspaces.findIndex(({ name }) => name.toLowerCase() > key);
    return index === -1
        ? [...workspaces, created]
        : workspaces.toSpliced(index, 0, created);
}
