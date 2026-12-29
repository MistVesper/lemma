import { useTheme } from "next-themes";

import { Toaster } from "@/ui/primitives/sonner";

const TOAST_OFFSET = { bottom: 24, right: 24 };
const TOAST_MOBILE_OFFSET = { bottom: 16 };

/** The toast host in the current theme, at the bottom right of the window. */
export function AppToaster() {
    const { resolvedTheme } = useTheme();

    return (
        <Toaster
            theme={resolvedTheme === "dark" ? "dark" : "light"}
            offset={TOAST_OFFSET}
            mobileOffset={TOAST_MOBILE_OFFSET}
        />
    );
}
