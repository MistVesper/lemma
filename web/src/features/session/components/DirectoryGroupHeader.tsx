import {
    AnimateIcon,
    ChevronRightIcon,
    cn,
    PlusIcon,
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@lemma/ui";
import { useTranslation } from "react-i18next";

export interface DirectoryGroupHeaderProps {
    directory: string;
    label: string;
    panelId: string;
    collapsed: boolean;
    highlighted: boolean;
    onToggle: () => void;
    onNewInDirectory?: ((directory: string | undefined) => void) | undefined;
}

/**
 * Collapsible directory group header row with path tooltip and hover
 * new-session button.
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

    return (
        <div className="group/dir flex h-7 items-center gap-1 rounded-md px-2">
            <DirectoryToggle
                directory={directory}
                label={label}
                panelId={panelId}
                collapsed={collapsed}
                highlighted={highlighted}
                onToggle={onToggle}
            />
            {onNewInDirectory !== undefined && (
                <Tooltip>
                    <AnimateIcon
                        animateOnHover
                        asChild
                    >
                        <TooltipTrigger
                            render={
                                <button
                                    type="button"
                                    aria-label={t("sidebar.newInDirectory", {
                                        directory: label,
                                    })}
                                    onClick={() =>
                                        onNewInDirectory(
                                            directory === ""
                                                ? undefined
                                                : directory,
                                        )
                                    }
                                    className="flex size-6 shrink-0 cursor-pointer items-center justify-center rounded-sm text-muted-foreground opacity-100 ring-brand/60 outline-hidden transition-opacity duration-fast group-focus-within/dir:opacity-100 group-hover/dir:opacity-100 hover:bg-accent hover:text-foreground focus-visible:opacity-100 focus-visible:ring-2 md:opacity-0"
                                />
                            }
                        >
                            <PlusIcon className="size-3.5" />
                        </TooltipTrigger>
                    </AnimateIcon>
                    <TooltipContent>
                        {t("sidebar.newInDirectory", { directory: label })}
                    </TooltipContent>
                </Tooltip>
            )}
        </div>
    );
}

function DirectoryToggle({
    directory,
    label,
    panelId,
    collapsed,
    highlighted,
    onToggle,
}: {
    directory: string;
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
                "flex min-w-0 flex-1 cursor-pointer items-center gap-1 rounded-sm text-left text-caption ring-brand/60 outline-hidden hover:text-foreground focus-visible:ring-2",
                highlighted
                    ? "font-medium text-foreground"
                    : "text-muted-foreground",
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

    if (directory === "") {
        return button;
    }

    return (
        <Tooltip>
            <TooltipTrigger render={button} />
            <TooltipContent side="right">{directory}</TooltipContent>
        </Tooltip>
    );
}
