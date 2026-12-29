import { useTranslation } from "react-i18next";

import { formatModShortcut } from "@/ui/lib/shortcut";
import {
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
} from "@/ui/primitives/sidebar-menu";

import { useStartSession } from "./useStartSession";

/**
 * The sidebar button that opens the home view for a new session, showing a
 * hover-revealed platform shortcut badge.
 */
export function NewSessionButton() {
    const { t } = useTranslation();
    const start = useStartSession();

    return (
        <SidebarMenu>
            <SidebarMenuItem>
                <SidebarMenuButton
                    aria-keyshortcuts="Control+N Meta+N"
                    shortcut={formatModShortcut("n")}
                    onClick={start}
                >
                    <span className="truncate">{t("sidebar.newSession")}</span>
                </SidebarMenuButton>
            </SidebarMenuItem>
        </SidebarMenu>
    );
}
