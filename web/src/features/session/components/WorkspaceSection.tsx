import Trash2Icon from "lucide-react/icons/trash";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { Workspace } from "@/gen/wire/Workspace";
import { FailureNotice } from "@/store/failure-notice";
import { showFailureToast } from "@/store/failure-toast";
import type { LoadState } from "@/store/loaded-hook";
import { LoadFailure } from "@/store/LoadFailure";
import { IconButton } from "@/ui/composites/IconButton";
import { ListRow } from "@/ui/composites/ListRow";
import { PaneSection } from "@/ui/composites/PaneSection";
import { TruncatedText } from "@/ui/composites/TruncatedText";
import { Checkbox } from "@/ui/primitives/checkbox";
import { Label } from "@/ui/primitives/label";
import { ScrollArea } from "@/ui/primitives/scroll-area";
import { Skeleton } from "@/ui/primitives/skeleton";

import { deleteWorkspace } from "../useWorkspaces";
import { WorkspaceCreateForm } from "./WorkspaceCreateForm";
import { WorkspaceDeleteDialog } from "./WorkspaceDeleteDialog";

interface WorkspaceSectionProps {
    workspaces: readonly Workspace[];
    loadState: LoadState;
    /** The paths of the directories chosen so far. */
    selected: readonly string[];
    onRetry: () => void;
    onAdd: (path: string) => void;
    onRemove: (path: string) => void;
}

/** Creates, selects, and deletes the workspaces of the engine. */
export function WorkspaceSection({
    workspaces,
    loadState,
    selected,
    onRetry,
    onAdd,
    onRemove,
}: WorkspaceSectionProps) {
    const { t } = useTranslation();
    const [deleteDialog, setDeleteDialog] = useState<{
        workspace: Workspace;
        open: boolean;
    } | null>(null);

    const closeDelete = () =>
        setDeleteDialog((current) =>
            current === null ? null : { ...current, open: false },
        );

    const confirmDelete = async (workspace: Workspace) => {
        closeDelete();
        try {
            await deleteWorkspace(workspace);
            onRemove(workspace.path);
        } catch (error) {
            showFailureToast(error, t);
        }
    };

    return (
        <PaneSection
            title={t("session.workspaces")}
            divider="none"
        >
            {loadState.status === "loading" && (
                <output aria-label={t("common.loading")}>
                    <Skeleton className="h-18 w-full" />
                </output>
            )}
            {loadState.status === "error" && (
                <LoadFailure
                    layout="inline"
                    onRetry={onRetry}
                >
                    <FailureNotice
                        cause={loadState.error}
                        t={t}
                    />
                </LoadFailure>
            )}
            {loadState.status === "ready" && (
                <>
                    <WorkspaceCreateForm
                        onCreated={(created) => onAdd(created.path)}
                    />
                    {workspaces.length === 0 ? (
                        <p className="text-small text-text-secondary">
                            {t("session.noWorkspaces")}
                        </p>
                    ) : (
                        <ScrollArea
                            fade
                            className="max-h-40"
                        >
                            <ul className="flex flex-col">
                                {workspaces.map((workspace) => (
                                    <li key={workspace.name}>
                                        <ListRow
                                            render={<Label />}
                                            leading={
                                                <Checkbox
                                                    checked={selected.includes(
                                                        workspace.path,
                                                    )}
                                                    onCheckedChange={(
                                                        checked,
                                                    ) => {
                                                        if (checked) {
                                                            onAdd(
                                                                workspace.path,
                                                            );
                                                        } else {
                                                            onRemove(
                                                                workspace.path,
                                                            );
                                                        }
                                                    }}
                                                />
                                            }
                                            title={
                                                <TruncatedText>
                                                    {workspace.name}
                                                </TruncatedText>
                                            }
                                            actions={
                                                <IconButton
                                                    size="xs"
                                                    label={t(
                                                        "session.deleteWorkspace",
                                                        {
                                                            name: workspace.name,
                                                        },
                                                    )}
                                                    onClick={() =>
                                                        setDeleteDialog({
                                                            workspace,
                                                            open: true,
                                                        })
                                                    }
                                                >
                                                    <Trash2Icon />
                                                </IconButton>
                                            }
                                        />
                                    </li>
                                ))}
                            </ul>
                        </ScrollArea>
                    )}
                </>
            )}
            <WorkspaceDeleteDialog
                open={deleteDialog?.open === true}
                name={deleteDialog?.workspace.name ?? ""}
                onConfirm={() => {
                    if (deleteDialog?.open === true) {
                        void confirmDelete(deleteDialog.workspace);
                    }
                }}
                onClose={closeDelete}
            />
        </PaneSection>
    );
}
