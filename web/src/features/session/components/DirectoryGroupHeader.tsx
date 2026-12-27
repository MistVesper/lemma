import { useTranslation } from "react-i18next";

import {
    ChevronRightIcon,
    cn,
    PlusIcon,
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui";

import { useShownPath } from "../useWorkspaces";

export interface DirectoryGroupHeaderProps {
    directory: string;
    label: string;
    panelId: string;
    collapsed: boolean;
    highlighted: boolean;
    onToggle: () => void;
    onNewInDirectory?: ((directories: string[]) => void) | undefined;
}

/**
 * Collapsible directory group header row with hover new-session button and a
 * tooltip of the path of a host directory.
 */
export function DirectoryGroupHeader({
    directory,
    label,
    panelId,
    collapsed,
    highlighted,
    onToggle,
    onNewInDirectory,
}: DirectoryGroupHeaderProps) {
    const { t } = useTranslation();
    const shownPath = useShownPath();

    return (
        <div className="group/dir flex h-7 items-center gap-1 rounded-md px-2">
            <DirectoryToggle
                path={directory === "" ? undefined : shownPath(directory)}
                label={label}
                panelId={panelId}
                collapsed={collapsed}
                highlighted={highlighted}
                onToggle={onToggle}
            />
            {onNewInDirectory !== undefined && (
                <Tooltip>
                    <TooltipTrigger
                        render={
                            <button
                                type="button"
                                aria-label={t("sidebar.newInDirectory", {
                                    directory: label,
                                })}
                                onClick={() =>
                                    onNewInDirectory(
                                        directory === "" ? [] : [directory],
                                    )
                                }
                                className="flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-sm text-text-secondary opacity-100 transition-opacity duration-fast group-hover/dir:opacity-100 group-has-focus-visible/dir:opacity-100 hover:bg-hover hover:text-text focus-visible:bg-hover focus-visible:text-text focus-visible:opacity-100 focus-visible:outline-hidden contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid md:opacity-0"
                            />
                        }
                    >
                        <PlusIcon className="size-3.5" />
                    </TooltipTrigger>
                    <TooltipContent>
                        {t("sidebar.newInDirectory", { directory: label })}
                    </TooltipContent>
                </Tooltip>
            )}
        </div>
    );
}

function DirectoryToggle({
    path,
    label,
    panelId,
    collapsed,
    highlighted,
    onToggle,
}: {
    path: string | undefined;
    label: string;
    panelId: string;
    collapsed: boolean;
    highlighted: boolean;
    onToggle: () => void;
}) {
    const button = (
        <button
            type="button"
            aria-expanded={!collapsed}
            aria-controls={panelId}
            onClick={onToggle}
            className={cn(
                "flex min-w-0 flex-1 cursor-pointer items-center gap-1 rounded-sm text-left text-caption hover:text-text focus-visible:text-text focus-visible:outline-hidden contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid",
                highlighted ? "font-medium text-text" : "text-text-secondary",
            )}
        >
            <span
                className={cn(
                    "inline-flex shrink-0 transition-transform duration-fast ease-enter motion-reduce:transition-none",
                    !collapsed && "rotate-90",
                )}
            >
                <ChevronRightIcon className="size-3.5" />
            </span>
            <span className="truncate">{label}</span>
        </button>
    );

    if (path === undefined) {
        return button;
    }

    return (
        <Tooltip>
            <TooltipTrigger render={button} />
            <TooltipContent side="right">{path}</TooltipContent>
        </Tooltip>
    );
}
