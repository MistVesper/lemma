import { ViewTransition } from "react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { useSidebar } from "@/ui/hooks/useSidebar";
import { cn } from "@/ui/lib/cn";
import { Sidebar, SidebarInset } from "@/ui/primitives/sidebar";
import { Surface } from "@/ui/primitives/surface";

import { SidebarToggleButton } from "./SidebarToggleButton";

/**
 * A shell layout: the fixed-width `sidebar` beside the page content, with a
 * floating reopen trigger when collapsed or on mobile. Content starts below the
 * trigger, except in a frame wide enough for its centered column to clear it.
 */
export function ShellFrame({
    sidebar,
    children,
}: {
    sidebar: ReactNode;
    children: ReactNode;
}) {
    const { t } = useTranslation();
    const { isMobile, open } = useSidebar();
    const collapsed = isMobile || !open;

    return (
        <>
            <Sidebar label={t("sidebar.title")}>{sidebar}</Sidebar>
            <SidebarInset className="overflow-hidden">
                <div className="@container/shell relative flex min-h-0 flex-1 flex-col">
                    {collapsed && (
                        <Surface
                            variant="floating"
                            className="absolute top-3 left-3 z-20"
                        >
                            <SidebarToggleButton />
                        </Surface>
                    )}
                    <ViewTransition
                        name="shell-main"
                        share="ui-rise"
                        default="none"
                    >
                        <div
                            className={cn(
                                "flex min-h-0 flex-1 flex-col",
                                collapsed && "pt-13 @4xl/shell:pt-0",
                            )}
                        >
                            {children}
                        </div>
                    </ViewTransition>
                </div>
            </SidebarInset>
        </>
    );
}
