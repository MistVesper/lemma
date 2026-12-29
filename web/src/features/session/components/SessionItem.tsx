import EllipsisIcon from "lucide-react/icons/ellipsis";
import PencilIcon from "lucide-react/icons/pencil";
import Trash2Icon from "lucide-react/icons/trash";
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
} from "@/ui/primitives/dropdown-menu";
import {
    SidebarMenuAction,
    SidebarMenuButton,
    SidebarMenuHint,
    SidebarMenuItem,
} from "@/ui/primitives/sidebar-menu";
import { StatusDot } from "@/ui/primitives/status-dot";
import {
    Tooltip,
    TooltipContent,
    TooltipTrigger,
} from "@/ui/primitives/tooltip";

import { formatSessionTime } from "../grouping";

interface SessionItemProps {
    listed: ListedSession;
    active: boolean;
    onOpen: (id: string) => void;
    onRequestRename: (session: Session) => void;
    onDelete: (id: string) => void;
}

const MARKER_TONES = {
    running: "live",
    failed: "danger",
    finished: "completion",
} as const satisfies Record<SessionMarker, string>;

const MARKER_LABELS = {
    running: "session.markerRunning",
    failed: "session.markerFailed",
    finished: "session.markerFinished",
} as const satisfies Record<SessionMarker, string>;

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
    const { t } = useTranslation();
    if (marker !== undefined) {
        return (
            <>
                <StatusDot tone={MARKER_TONES[marker]} />
                <span className="sr-only">{t(MARKER_LABELS[marker])}</span>
            </>
        );
    }
    return timeText === "" ? null : (
        <SidebarMenuHint>{timeText}</SidebarMenuHint>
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
                        <span className="shrink-0 text-caption text-text-tertiary tabular-nums">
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
                            <span className="text-text-secondary">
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
                    {t("common.delete")}
                </DropdownMenuItem>
            </SessionActions>
        </SidebarMenuItem>
    );
}
