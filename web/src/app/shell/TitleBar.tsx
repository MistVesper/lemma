import { useTheme } from "next-themes";
import { useEffect } from "react";

import { getPlatform } from "@/platform/platform";
import { useScrimOpen } from "@/ui/hooks/useScrimOpen";

/**
 * Transparent desktop drag strip; syncs Electron's native window control
 * overlay to the active theme's canvas background, dimmed under the scrim of an
 * open modal.
 */
export function TitleBar() {
    const { titlebarHeight, window: windowCaps } = getPlatform();
    const { resolvedTheme } = useTheme();
    const scrimOpen = useScrimOpen();

    useEffect(() => {
        const theme = resolvedTheme === "dark" ? "dark" : "light";
        windowCaps.setTitleBar(scrimOpen ? `${theme}-dimmed` : theme);
    }, [windowCaps, resolvedTheme, scrimOpen]);

    return titlebarHeight > 0 ? (
        <div
            className="app-titlebar"
            onDoubleClick={() => {
                windowCaps.toggleMaximize();
            }}
        />
    ) : null;
}
