import { useEffect, useId, useState } from "react";
import type { Dispatch, SetStateAction } from "react";
import { useTranslation } from "react-i18next";

import type { Session } from "@/gen/lemma/v1/session_pb";
import { FailureNotice } from "@/store/failure-notice";
import {
    Button,
    SidebarGroup,
    SidebarGroupContent,
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
    Skeleton,
    useSidebar,
} from "@/ui";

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
    onNewInDirectory?: ((directory: string | undefined) => void) | undefined;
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
    const idPrefix = useId();
    const { setOpenMobile } = useSidebar();
    const {
        list: sessions,
        loadState,
        unseenDoneIds,
        erroredIds,
        refresh,
        markSeen,
    } = useSessions((s) => ({
        list: s.list,
        loadState: s.loadState,
        unseenDoneIds: s.unseenDoneIds,
        erroredIds: s.erroredIds,
        refresh: s.refresh,
        markSeen: s.markSeen,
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
            <div className="flex flex-col items-start gap-2.5 px-4 pt-6 text-small text-muted-foreground">
                <div>
                    <FailureNotice
                        cause={loadState.error}
                        t={t}
                    />
                </div>
                <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onClick={() => void refresh()}
                >
                    {t("common.retry")}
                </Button>
            </div>
        );
    }

    const groups = groupSessions(sessions);

    return (
        <>
            {groups.map((group, groupIndex) => {
                const panelId = `${idPrefix}-${groupIndex}`;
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
                const highlighted =
                    isNewSessionView &&
                    group.directory === (activeNewDirectory ?? "");

                return (
                    <SidebarGroup key={group.directory}>
                        <DirectoryGroupHeader
                            directory={group.directory}
                            label={label}
                            panelId={panelId}
                            collapsed={collapsed}
                            highlighted={highlighted}
                            onToggle={() =>
                                toggleSet(setCollapsedDirs, group.directory)
                            }
                            onNewInDirectory={onNewInDirectory}
                        />
                        <div
                            id={panelId}
                            className="grid-collapse"
                            data-open={!collapsed}
                            inert={collapsed}
                        >
                            <div>
                                <SidebarGroupContent>
                                    <SidebarMenu>
                                        {visible.map((session) => (
                                            <SessionItem
                                                key={session.id}
                                                session={session}
                                                active={
                                                    session.id ===
                                                    activeSessionId
                                                }
                                                unseenDone={
                                                    session.id !==
                                                        activeSessionId &&
                                                    unseenDoneIds.has(
                                                        session.id,
                                                    )
                                                }
                                                errored={erroredIds.has(
                                                    session.id,
                                                )}
                                                onOpen={(id) => {
                                                    markSeen(id);
                                                    setOpenMobile(false);
                                                    onOpenSession(id);
                                                }}
                                                onRequestRename={
                                                    onRequestRename
                                                }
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
                                                    <span className="text-caption text-subtle-foreground">
                                                        {t(
                                                            "sidebar.moreSessions",
                                                            {
                                                                count: hiddenCount,
                                                            },
                                                        )}
                                                    </span>
                                                </SidebarMenuButton>
                                            </SidebarMenuItem>
                                        )}
                                    </SidebarMenu>
                                </SidebarGroupContent>
                            </div>
                        </div>
                    </SidebarGroup>
                );
            })}
        </>
    );
}
