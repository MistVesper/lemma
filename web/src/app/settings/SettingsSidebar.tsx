import { ViewTransition } from "react";

import { SidebarContent, SidebarHeader } from "@/ui/primitives/sidebar";

import { AppBrand } from "../shell/AppBrand";
import { BackHomeButton } from "./BackHomeButton";
import { SettingsNav } from "./SettingsNav";

/** The settings sidebar: brand, back-to-sessions link, and settings navigation. */
export function SettingsSidebar() {
    return (
        <>
            <ViewTransition
                name="shell-sidebar-header"
                share="ui-from-end"
                default="none"
            >
                <SidebarHeader>
                    <div className="flex h-8.5 items-center pl-1.5">
                        <AppBrand />
                    </div>
                    <BackHomeButton />
                </SidebarHeader>
            </ViewTransition>
            <SidebarContent>
                <ViewTransition
                    name="shell-sidebar"
                    share="ui-from-end"
                    default="none"
                >
                    <div className="flex flex-col">
                        <SettingsNav />
                    </div>
                </ViewTransition>
            </SidebarContent>
        </>
    );
}
