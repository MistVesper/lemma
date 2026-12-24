import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { ListedSession } from "@/gen/surface/ListedSession";
import type { SessionMarker } from "@/gen/surface/SessionMarker";
import type { Session } from "@/gen/wire/Session";
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuTrigger,
    EllipsisIcon,
    PencilIcon,
    SidebarMenuAction,
    SidebarMenuButton,
    SidebarMenuItem,
    Tooltip,
    TooltipContent,
    TooltipTrigger,
    Trash2Icon,
} from "@/ui";

import { formatSessionTime } from "../grouping";

interface SessionItemProps {
    listed: ListedSession;
    active: boolean;
    onOpen: (id: string) => void;
    onRequestRename: (session: Session) => void;
    onDelete: (id: string) => void;
}

function SessionActions({ children }: { children: ReactNode }) {
    const { t } = useTranslation();
    return (
        <DropdownMenu>
            <Tooltip>
                <TooltipTrigger
                    render={
                        <DropdownMenuTrigger
                            render={
                                <SidebarMenuAction
                                    showOnHover
                                    aria-label={t("session.actions")}
                                />
                            }
                        />
                    }
                >
                    <EllipsisIcon />
                </TooltipTrigger>
                <TooltipContent>{t("session.actions")}</TooltipContent>
            </Tooltip>
            <DropdownMenuContent
                align="end"
                sideOffset={4}
            >
                {children}
            </DropdownMenuContent>
        </DropdownMenu>
    );
}

function TrailingIndicator({
    marker,
    timeText,
}: {
    marker: SessionMarker | undefined;
    timeText: string;
}) {
    if (marker === "running") {
        return (
            <span
                aria-hidden="true"
                className="live-dot shrink-0"
            />
        );
    }
    if (marker === "failed") {
        return (
            <span
                aria-hidden="true"
                data-slot="session-error-dot"
                className="size-1.5 shrink-0 rounded-full bg-destructive"
            />
        );
    }
    if (marker === "finished") {
        return (
            <span
                aria-hidden="true"
                className="size-1.5 shrink-0 bg-completion"
            />
        );
    }
    if (timeText === "") {
        return null;
    }
    return (
        <span className="hidden shrink-0 text-caption text-subtle-foreground tabular-nums group-focus-within/menu-item:inline group-hover/menu-item:inline pointer-coarse:inline">
            {timeText}
        </span>
    );
}

/**
 * Single session row with trailing running/failed/finished marker, hover time,
 * tooltip, and actions menu; a session bound to several directories counts the
 * ones beyond its group's directory.
 */
export function SessionItem({
    listed: { session, marker },
    active,
    onOpen,
    onRequestRename,
    onDelete,
}: SessionItemProps) {
    const { t } = useTranslation();
    const timeText = formatSessionTime(session.updatedAt);
    const titleLabel =
        session.title === "" ? t("sidebar.newSession") : session.title;
    const directoryCount = session.directories.length;

    return (
        <SidebarMenuItem>
            <Tooltip>
                <TooltipTrigger
                    render={
                        <SidebarMenuButton
                            isActive={active}
                            onClick={() => onOpen(session.id)}
                        />
                    }
                >
                    <span className="min-w-0 flex-1 truncate">
                        {titleLabel}
                    </span>
                    {directoryCount > 1 && (
                        <span className="shrink-0 text-caption text-subtle-foreground tabular-nums">
                            +{directoryCount - 1}
                        </span>
                    )}
                    <TrailingIndicator
                        marker={marker}
                        timeText={timeText}
                    />
                </TooltipTrigger>
                <TooltipContent side="right">
                    <div className="flex flex-col">
                        <span>{titleLabel}</span>
                        {directoryCount > 1 && (
                            <span className="opacity-80">
                                {t("session.directoryCount", {
                                    count: directoryCount,
                                })}
                            </span>
                        )}
                    </div>
                </TooltipContent>
            </Tooltip>
            <SessionActions>
                <DropdownMenuItem onClick={() => onRequestRename(session)}>
                    <PencilIcon />
                    {t("session.rename")}
                </DropdownMenuItem>
                <DropdownMenuItem
                    variant="destructive"
                    onClick={() => onDelete(session.id)}
                >
                    <Trash2Icon />
                    {t("session.delete")}
                </DropdownMenuItem>
            </SessionActions>
        </SidebarMenuItem>
    );
}
