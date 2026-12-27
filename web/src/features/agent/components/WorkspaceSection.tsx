import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

import { deleteWorkspace } from "@/features/session";
import type { Workspace } from "@/gen/wire/Workspace";
import { FailureNotice } from "@/store/failure-notice";
import { showFailureToast } from "@/store/failure-toast";
import type { LoadState } from "@/store/loaded-hook";
import {
    Button,
    Checkbox,
    IconButton,
    Label,
    ListRow,
    ScrollArea,
    Skeleton,
    Trash2Icon,
} from "@/ui";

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
    const headingId = useId();
    const [deleting, setDeleting] = useState<Workspace | null>(null);

    const confirmDelete = async (workspace: Workspace) => {
        setDeleting(null);
        try {
            await deleteWorkspace(workspace);
            onRemove(workspace.path);
        } catch (error) {
            showFailureToast(error, t);
        }
    };

    return (
        <section
            aria-labelledby={headingId}
            className="flex min-w-0 flex-col gap-2"
        >
            <h3
                id={headingId}
                className="text-body font-medium"
            >
                {t("session.workspaces")}
            </h3>
            {loadState.status === "loading" && (
                <output aria-label={t("common.loading")}>
                    <Skeleton className="h-18 w-full" />
                </output>
            )}
            {loadState.status === "error" && (
                <div className="flex flex-wrap items-center justify-between gap-2 text-small text-text-secondary">
                    <FailureNotice
                        cause={loadState.error}
                        t={t}
                    />
                    <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        onClick={onRetry}
                    >
                        {t("common.retry")}
                    </Button>
                </div>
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
                                            title={workspace.name}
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
                                                        setDeleting(workspace)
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
            {deleting !== null && (
                <WorkspaceDeleteDialog
                    name={deleting.name}
                    onConfirm={() => void confirmDelete(deleting)}
                    onClose={() => setDeleting(null)}
                />
            )}
        </section>
    );
}
