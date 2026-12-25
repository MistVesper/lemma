import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

import { deleteWorkspace } from "@/features/session";
import type { Workspace } from "@/gen/wire/Workspace";
import { FailureNotice } from "@/store/failure-notice";
import { showFailureToast } from "@/store/failure-toast";
import type { LoadState } from "@/store/loaded-hook";
import { Button, Checkbox, Skeleton, Trash2Icon } from "@/ui";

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
    onCreated: (workspace: Workspace) => void;
    onDeleted: (workspace: Workspace) => void;
}

/** Creates, selects, and deletes the workspaces of the engine. */
export function WorkspaceSection({
    workspaces,
    loadState,
    selected,
    onRetry,
    onAdd,
    onRemove,
    onCreated,
    onDeleted,
}: WorkspaceSectionProps) {
    const { t } = useTranslation();
    const headingId = useId();
    const [deleting, setDeleting] = useState<Workspace | null>(null);

    const confirmDelete = async (workspace: Workspace) => {
        setDeleting(null);
        try {
            await deleteWorkspace({ name: workspace.name });
            onDeleted(workspace);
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
                <div className="flex flex-wrap items-center justify-between gap-2 text-small text-muted-foreground">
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
                    <WorkspaceCreateForm onCreated={onCreated} />
                    {workspaces.length === 0 ? (
                        <p className="text-small text-muted-foreground">
                            {t("session.noWorkspaces")}
                        </p>
                    ) : (
                        <ul className="flex max-h-40 flex-col overflow-y-auto">
                            {workspaces.map((workspace) => (
                                <li
                                    key={workspace.name}
                                    className="flex items-center gap-1 rounded-md pr-1 hover:bg-accent"
                                >
                                    <label className="flex h-8 min-w-0 flex-1 items-center gap-2 px-2 text-small">
                                        <Checkbox
                                            checked={selected.includes(
                                                workspace.path,
                                            )}
                                            onCheckedChange={(checked) => {
                                                if (checked) {
                                                    onAdd(workspace.path);
                                                } else {
                                                    onRemove(workspace.path);
                                                }
                                            }}
                                        />
                                        <span className="min-w-0 truncate">
                                            {workspace.name}
                                        </span>
                                    </label>
                                    <Button
                                        type="button"
                                        variant="ghost"
                                        size="icon-xs"
                                        aria-label={t(
                                            "session.deleteWorkspace",
                                            { name: workspace.name },
                                        )}
                                        onClick={() => setDeleting(workspace)}
                                    >
                                        <Trash2Icon />
                                    </Button>
                                </li>
                            ))}
                        </ul>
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
