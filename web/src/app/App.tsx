import { ThemeProvider } from "next-themes";
import { RouterProvider } from "react-router/dom";

import { DEFAULT_THEME, THEME_STORAGE_KEY } from "@/features/preferences/theme";
import { IconProvider } from "@/ui/primitives/icon-provider";

import { router } from "./router";
import { AppToaster } from "./shell/AppToaster";
import { AppTooltipProvider } from "./shell/AppTooltipProvider";
import { TitleBar } from "./shell/TitleBar";

export function App() {
    return (
        <ThemeProvider
            attribute="class"
            storageKey={THEME_STORAGE_KEY}
            defaultTheme={DEFAULT_THEME}
            disableTransitionOnChange
            scriptProps={{ type: "application/json" }}
        >
            <IconProvider>
                <TitleBar />
                <AppTooltipProvider>
                    <RouterProvider router={router} />
                    <AppToaster />
                </AppTooltipProvider>
            </IconProvider>
        </ThemeProvider>
    );
}
