import { Outlet } from "react-router";

import { SaveStatusHost } from "@/ui/composites/SaveStatusHost";

import { ShellFrame } from "../shell/ShellFrame";
import { SettingsSidebar } from "./SettingsSidebar";

/**
 * The layout route of the settings pages; each page shows its own heading, and
 * its save status floats at the top center of the pane.
 */
export function SettingsLayout() {
    return (
        <ShellFrame sidebar={<SettingsSidebar />}>
            <SaveStatusHost>
                <Outlet />
            </SaveStatusHost>
        </ShellFrame>
    );
}
