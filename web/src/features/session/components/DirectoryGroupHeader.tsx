import PlusIcon from "lucide-react/icons/plus";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { SidebarGroupHeader } from "@/ui/composites/SidebarGroupHeader";

import { useShownPath } from "../useWorkspaces";

export interface DirectoryGroupHeaderProps {
    directory: string;
    label: string;
    open: boolean;
    /** Whether the new session on screen starts in this directory. */
    active: boolean;
    onToggle: () => void;
    onNewInDirectory?: ((directories: string[]) => void) | undefined;
    /** The sessions of the group. */
    children: ReactNode;
}

/**
 * Collapsible directory group header with a new-session button and a tooltip of
 * the path of a host directory.
 */
export function DirectoryGroupHeader({
    directory,
    label,
    open,
    active,
    onToggle,
    onNewInDirectory,
    children,
}: DirectoryGroupHeaderProps) {
    const { t } = useTranslation();
    const shownPath = useShownPath();

    return (
        <SidebarGroupHeader
            label={label}
            tooltip={directory === "" ? undefined : shownPath(directory)}
            active={active}
            action={
                onNewInDirectory === undefined
                    ? undefined
                    : {
                          label: t("sidebar.newInDirectory", {
                              directory: label,
                          }),
                          icon: <PlusIcon />,
                          onClick: () =>
                              onNewInDirectory(
                                  directory === "" ? [] : [directory],
                              ),
                      }
            }
            open={open}
            onOpenChange={onToggle}
        >
            {children}
        </SidebarGroupHeader>
    );
}
