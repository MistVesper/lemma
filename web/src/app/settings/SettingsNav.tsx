import { useTranslation } from "react-i18next";
import { NavLink, useMatch } from "react-router";

import { useProviders } from "@/features/provider/useProviders";
import { isWebProviderActive } from "@/features/web-provider/store";
import { useWebProviders } from "@/features/web-provider/useWebProviders";
import { useSidebar } from "@/ui/hooks/useSidebar";
import {
    SidebarGroup,
    SidebarGroupContent,
    SidebarGroupLabel,
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
} from "@/ui/primitives/sidebar-menu";

import { paths } from "../route-paths";
import type { SettingsSegment } from "../route-paths";
import { SETTINGS_GROUPS } from "./settings-pages";

/**
 * Settings pages in the sidebar, grouped with enabled counts for providers and
 * web backends.
 */
export function SettingsNav() {
    const { t } = useTranslation();
    const providers = useProviders((s) => ({
        ready: s.loadState.status === "ready",
        list: s.list,
    }));
    const webProviders = useWebProviders((s) => ({
        ready: s.loadState.status === "ready",
        list: s.list,
    }));

    const countFor = (segment: SettingsSegment): number | undefined => {
        switch (segment) {
            case "providers":
                return providers.ready
                    ? providers.list.filter(({ endpoints }) =>
                          endpoints.some(({ enabled }) => enabled),
                      ).length
                    : undefined;
            case "web":
                return webProviders.ready
                    ? webProviders.list.filter(isWebProviderActive).length
                    : undefined;
            case "appearance":
            case "environment":
                return undefined;
        }
    };

    return SETTINGS_GROUPS.map((group) => (
        <SidebarGroup key={group.labelKey}>
            <SidebarGroupLabel>{t(group.labelKey)}</SidebarGroupLabel>
            <SidebarGroupContent>
                <SidebarMenu>
                    {group.pages.map((page) => (
                        <NavItem
                            key={page.segment}
                            label={t(page.titleKey)}
                            count={countFor(page.segment)}
                            to={paths.settingsPage(page.segment)}
                        />
                    ))}
                </SidebarMenu>
            </SidebarGroupContent>
        </SidebarGroup>
    ));
}

function NavItem({
    label,
    count,
    to,
}: {
    label: string;
    count: number | undefined;
    to: string;
}) {
    const { setOpenMobile } = useSidebar();
    const active = useMatch(to) !== null;
    return (
        <SidebarMenuItem>
            <SidebarMenuButton
                isActive={active}
                className="justify-between"
                render={<NavLink to={to} />}
                onClick={() => setOpenMobile(false)}
            >
                <span className="truncate">{label}</span>
                {count !== undefined && (
                    <span className="text-caption text-text-tertiary tabular-nums">
                        {count}
                    </span>
                )}
            </SidebarMenuButton>
        </SidebarMenuItem>
    );
}
