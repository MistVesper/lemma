import { useEffect, useState } from "react";
import type { Dispatch, SetStateAction } from "react";
import { useTranslation } from "react-i18next";

import type { Session } from "@/gen/wire/Session";
import { FailureNotice } from "@/store/failure-notice";
import { LoadFailure } from "@/store/LoadFailure";
import { useSidebar } from "@/ui/hooks/useSidebar";
import {
    SidebarGroup,
    SidebarGroupContent,
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
} from "@/ui/primitives/sidebar-menu";
import { Skeleton } from "@/ui/primitives/skeleton";

import {
    directoryBasename,
    groupSessions,
    visibleDirectorySessions,
} from "../grouping";
import { setViewingSession, useSessions } from "../useSessions";
import { DirectoryGroupHeader } from "./DirectoryGroupHeader";
import { SessionItem } from "./SessionItem";

interface SessionGroupsProps {
    activeSessionId?: string | undefined;
    activeNewDirectory?: string | undefined;
    isNewSessionView: boolean;
    onOpenSession: (id: string) => void;
    onNewInDirectory?: ((directories: string[]) => void) | undefined;
    onRequestRename: (session: Session) => void;
    onDeleteSession: (id: string) => void;
}

const SKELETON_ROW_WIDTHS = ["w-4/5", "w-3/5", "w-2/3", "w-1/2", "w-3/4"];

function toggleSet(
    setState: Dispatch<SetStateAction<Set<string>>>,
    key: string,
) {
    setState((prev) => {
        const next = new Set(prev);
        if (next.has(key)) {
            next.delete(key);
        } else {
            next.add(key);
        }
        return next;
    });
}

/** Session groups by directory with loading skeleton and retryable error state. */
export function SessionGroups({
    activeSessionId,
    activeNewDirectory,
    isNewSessionView,
    onOpenSession,
    onNewInDirectory,
    onRequestRename,
    onDeleteSession,
}: SessionGroupsProps) {
    const { t } = useTranslation();
    const { setOpenMobile } = useSidebar();
    const {
        list: sessions,
        loadState,
        refresh,
    } = useSessions((s) => ({
        list: s.list,
        loadState: s.loadState,
        refresh: s.refresh,
    }));
    const [collapsedDirs, setCollapsedDirs] = useState<Set<string>>(
        () => new Set(),
    );
    const [expandedDirs, setExpandedDirs] = useState<Set<string>>(
        () => new Set(),
    );

    useEffect(() => {
        setViewingSession(activeSessionId ?? null);
        return () => {
            setViewingSession(null);
        };
    }, [activeSessionId]);

    if (loadState.status === "loading") {
        return (
            <output
                aria-label={t("common.loading")}
                className="flex flex-col p-2 pt-10"
            >
                {SKELETON_ROW_WIDTHS.map((width) => (
                    <div
                        key={width}
                        className="flex h-8 items-center px-2"
                    >
                        <div className={width}>
                            <Skeleton
                                surface="sidebar"
                                className="h-3.5"
                            />
                        </div>
                    </div>
                ))}
            </output>
        );
    }

    if (loadState.status === "error") {
        return (
            <div className="px-4 pt-6">
                <LoadFailure
                    layout="inline"
                    onRetry={() => void refresh()}
                >
                    <FailureNotice
                        cause={loadState.error}
                        t={t}
                    />
                </LoadFailure>
            </div>
        );
    }

    const groups = groupSessions(sessions);

    return (
        <>
            {groups.map((group) => {
                const collapsed = collapsedDirs.has(group.directory);
                const expanded = expandedDirs.has(group.directory);
                const { visible, hiddenCount } = visibleDirectorySessions(
                    group.items,
                    expanded,
                );
                const label = directoryBasename(
                    group.directory,
                    t("sidebar.defaultWorkspace"),
                );
                const active =
                    isNewSessionView &&
                    group.directory === (activeNewDirectory ?? "");

                return (
                    <SidebarGroup key={group.directory}>
                        <DirectoryGroupHeader
                            directory={group.directory}
                            label={label}
                            open={!collapsed}
                            active={active}
                            onToggle={() =>
                                toggleSet(setCollapsedDirs, group.directory)
                            }
                            onNewInDirectory={onNewInDirectory}
                        >
                            <SidebarGroupContent>
                                <SidebarMenu>
                                    {visible.map((listed) => (
                                        <SessionItem
                                            key={listed.session.id}
                                            listed={listed}
                                            active={
                                                listed.session.id ===
                                                activeSessionId
                                            }
                                            onOpen={(id) => {
                                                setOpenMobile(false);
                                                onOpenSession(id);
                                            }}
                                            onRequestRename={onRequestRename}
                                            onDelete={onDeleteSession}
                                        />
                                    ))}
                                    {hiddenCount > 0 && (
                                        <SidebarMenuItem>
                                            <SidebarMenuButton
                                                size="sm"
                                                onClick={() =>
                                                    toggleSet(
                                                        setExpandedDirs,
                                                        group.directory,
                                                    )
                                                }
                                            >
                                                <span className="text-caption text-text-tertiary">
                                                    {t("sidebar.moreSessions", {
                                                        count: hiddenCount,
                                                    })}
                                                </span>
                                            </SidebarMenuButton>
                                        </SidebarMenuItem>
                                    )}
                                </SidebarMenu>
                            </SidebarGroupContent>
                        </DirectoryGroupHeader>
                    </SidebarGroup>
                );
            })}
        </>
    );
}
