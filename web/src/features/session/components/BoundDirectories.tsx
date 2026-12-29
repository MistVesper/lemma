import FolderIcon from "lucide-react/icons/folder";
import XIcon from "lucide-react/icons/x";
import { useTranslation } from "react-i18next";

import type { Workspace } from "@/gen/wire/Workspace";
import { IconButton } from "@/ui/composites/IconButton";
import { ListRow } from "@/ui/composites/ListRow";
import { TruncatedText } from "@/ui/composites/TruncatedText";
import { ScrollArea } from "@/ui/primitives/scroll-area";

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
            <ul className="flex flex-col">
                {directories.map((directory) => {
                    const workspace = workspaces.find(
                        ({ path }) => path === directory,
                    );
                    return (
                        <li key={directory}>
                            <ListRow
                                leading={
                                    <span className="text-text-tertiary">
                                        <FolderIcon size={14} />
                                    </span>
                                }
                                title={
                                    workspace === undefined ? (
                                        <span className="font-mono text-caption">
                                            <TruncatedText>
                                                {directory}
                                            </TruncatedText>
                                        </span>
                                    ) : (
                                        <TruncatedText>
                                            {workspace.name}
                                        </TruncatedText>
                                    )
                                }
                                actions={
                                    editable ? (
                                        <IconButton
                                            size="xs"
                                            label={t(
                                                "session.removeDirectory",
                                                {
                                                    name:
                                                        workspace?.name ??
                                                        lastPathSegment(
                                                            directory,
                                                        ),
                                                },
                                            )}
                                            onClick={() => onRemove(directory)}
                                        >
                                            <XIcon />
                                        </IconButton>
                                    ) : undefined
                                }
                            />
                        </li>
                    );
                })}
            </ul>
        </ScrollArea>
    );
}
