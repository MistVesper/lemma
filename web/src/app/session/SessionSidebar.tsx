import SettingsIcon from "lucide-react/icons/settings";
import { ViewTransition } from "react";
import { useTranslation } from "react-i18next";
import { Link, useNavigate } from "react-router";

import { forgetSession } from "@/features/agent/store";
import { SessionList } from "@/features/session/components/SessionList";
import { useNewSessionDirectories } from "@/features/session/useSessionDirectories";
import { useSidebar } from "@/ui/hooks/useSidebar";
import {
    SidebarContent,
    SidebarFooter,
    SidebarHeader,
} from "@/ui/primitives/sidebar";
import {
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
} from "@/ui/primitives/sidebar-menu";

import { paths, rememberSessionPath, sessionPath } from "../route-paths";
import { AppBrand } from "../shell/AppBrand";
import { SidebarToggleButton } from "../shell/SidebarToggleButton";
import { NewSessionButton } from "./NewSessionButton";
import { useStartSession } from "./useStartSession";

/**
 * The sessions sidebar: brand, collapse toggle, new session, directory-grouped
 * sessions, and settings link.
 */
export function SessionSidebar({ activeId }: { activeId: string | null }) {
    const { t } = useTranslation();
    const { setOpenMobile } = useSidebar();
    const navigate = useNavigate();
    const startSession = useStartSession();
    const { directories, selectDirectories } = useNewSessionDirectories();

    return (
        <>
            <ViewTransition
                name="shell-sidebar-header"
                share="ui-from-start"
                default="none"
            >
                <SidebarHeader>
                    <div className="flex h-8.5 items-center justify-between pl-1.5">
                        <AppBrand />
                        <SidebarToggleButton />
                    </div>
                    <NewSessionButton />
                </SidebarHeader>
            </ViewTransition>
            <SidebarContent>
                <ViewTransition
                    name="shell-sidebar"
                    share="ui-from-start"
                    default="none"
                >
                    <div className="flex flex-col">
                        <SessionList
                            activeSessionId={activeId ?? undefined}
                            activeNewDirectory={directories[0]}
                            isNewSessionView={activeId === null}
                            onSelectSession={(id) => {
                                setOpenMobile(false);
                                void navigate(paths.session(id));
                            }}
                            onNewInDirectory={(next) => {
                                selectDirectories(next);
                                startSession();
                            }}
                            onSessionDeleted={forgetSession}
                        />
                    </div>
                </ViewTransition>
            </SidebarContent>
            <SidebarFooter>
                <SidebarMenu>
                    <SidebarMenuItem>
                        <SidebarMenuButton
                            render={<Link to={paths.settings} />}
                            onClick={() => {
                                rememberSessionPath(sessionPath(activeId));
                                setOpenMobile(false);
                            }}
                        >
                            <SettingsIcon />
                            <span>{t("common.settings")}</span>
                        </SidebarMenuButton>
                    </SidebarMenuItem>
                </SidebarMenu>
            </SidebarFooter>
        </>
    );
}
