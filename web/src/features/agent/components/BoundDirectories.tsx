import { useTranslation } from "react-i18next";

import type { Workspace } from "@/gen/wire/Workspace";
import { Button, FolderIcon, ScrollArea, XIcon } from "@/ui";

import { lastPathSegment } from "../path-segment";

interface BoundDirectoriesProps {
    directories: readonly string[];
    /** The workspaces of the engine, which are shown by name instead of path. */
    workspaces: readonly Workspace[];
    editable: boolean;
    onRemove: (directory: string) => void;
}

/** The directories bound to a session; none bound means the default workspace. */
export function BoundDirectories({
    directories,
    workspaces,
    editable,
    onRemove,
}: BoundDirectoriesProps) {
    const { t } = useTranslation();

    if (directories.length === 0) {
        return (
            <p className="text-small text-text-secondary">
                {t("sidebar.defaultWorkspace")}
            </p>
        );
    }

    return (
        <ScrollArea
            fade
            className="max-h-40 shrink-0"
        >
            <ul className="flex flex-col gap-1">
                {directories.map((directory) => {
                    const workspace = workspaces.find(
                        ({ path }) => path === directory,
                    );
                    return (
                        <li
                            key={directory}
                            className="flex min-h-8 items-center gap-2 rounded-md bg-fill py-1 pr-1 pl-2.5"
                        >
                            {workspace === undefined ? (
                                <span className="min-w-0 flex-1 font-mono text-caption wrap-anywhere">
                                    {directory}
                                </span>
                            ) : (
                                <span className="flex min-w-0 flex-1 items-center gap-2 text-small">
                                    <span className="shrink-0 text-text-tertiary">
                                        <FolderIcon size={14} />
                                    </span>
                                    <span className="min-w-0 wrap-anywhere">
                                        {workspace.name}
                                    </span>
                                </span>
                            )}
                            {editable && (
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="icon-xs"
                                    aria-label={t("session.removeDirectory", {
                                        name:
                                            workspace?.name ??
                                            lastPathSegment(directory),
                                    })}
                                    onClick={() => onRemove(directory)}
                                >
                                    <XIcon />
                                </Button>
                            )}
                        </li>
                    );
                })}
            </ul>
        </ScrollArea>
    );
}
