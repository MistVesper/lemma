import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { useBlocker, useInRouterContext } from "react-router";

import { BrowserAdapter } from "@/platform/browser";
import { getPlatform } from "@/platform/platform";
import {
    AlertDialog,
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
} from "@/ui";

/**
 * Asks before unsaved changes are lost: in a dialog when another route opens,
 * and through the browser when the page unloads. The desktop app gets no unload
 * question, because Electron would keep its window open without showing one.
 */
export function UnsavedChangesGuard({ active }: { active: boolean }) {
    const inRouter = useInRouterContext();
    const inBrowser = getPlatform() instanceof BrowserAdapter;

    return (
        <>
            {active && inBrowser && <UnloadGuard />}
            {inRouter && <RouteGuard active={active} />}
        </>
    );
}

function UnloadGuard() {
    useEffect(() => {
        const askBeforeUnload = (event: BeforeUnloadEvent) =>
            event.preventDefault();
        window.addEventListener("beforeunload", askBeforeUnload);
        return () =>
            window.removeEventListener("beforeunload", askBeforeUnload);
    }, []);

    return null;
}

function RouteGuard({ active }: { active: boolean }) {
    const { t } = useTranslation();
    const blocker = useBlocker(active);

    return (
        <AlertDialog
            open={blocker.state === "blocked"}
            onOpenChange={() => blocker.reset?.()}
        >
            <AlertDialogContent size="sm">
                <AlertDialogHeader>
                    <AlertDialogTitle>
                        {t("environment.discardTitle")}
                    </AlertDialogTitle>
                    <AlertDialogDescription>
                        {t("environment.discardDescription")}
                    </AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                    <AlertDialogCancel>
                        {t("environment.keepEditing")}
                    </AlertDialogCancel>
                    <AlertDialogAction
                        variant="destructive"
                        onClick={() => blocker.proceed?.()}
                    >
                        {t("environment.discard")}
                    </AlertDialogAction>
                </AlertDialogFooter>
            </AlertDialogContent>
        </AlertDialog>
    );
}
