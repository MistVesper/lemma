import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { useBlocker, useInRouterContext } from "react-router";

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

import type { UnsavedGuard } from "../useUnsavedGuard";

/**
 * Asks before unsaved edits are lost to a pending leave, to a route change when
 * the form is under a router, or to closing the page.
 */
export function UnsavedChangesGuard({
    unsaved,
    pendingLeave,
    onSettle,
}: UnsavedGuard) {
    const inRouter = useInRouterContext();

    useEffect(() => {
        if (!unsaved) {
            return;
        }
        const handleBeforeUnload = (event: BeforeUnloadEvent) => {
            event.preventDefault();
        };
        window.addEventListener("beforeunload", handleBeforeUnload);
        return () =>
            window.removeEventListener("beforeunload", handleBeforeUnload);
    }, [unsaved]);

    return (
        <>
            {inRouter && <RouteChangeGuard unsaved={unsaved} />}
            <DiscardChangesDialog
                open={pendingLeave !== null}
                onKeep={onSettle}
                onDiscard={() => {
                    onSettle();
                    pendingLeave?.();
                }}
            />
        </>
    );
}

function RouteChangeGuard({ unsaved }: Pick<UnsavedGuard, "unsaved">) {
    const blocker = useBlocker(unsaved);

    return (
        <DiscardChangesDialog
            open={blocker.state === "blocked"}
            onKeep={() => blocker.reset?.()}
            onDiscard={() => blocker.proceed?.()}
        />
    );
}

function DiscardChangesDialog({
    open,
    onKeep,
    onDiscard,
}: {
    open: boolean;
    onKeep: () => void;
    onDiscard: () => void;
}) {
    const { t } = useTranslation();

    return (
        <AlertDialog
            open={open}
            onOpenChange={onKeep}
        >
            <AlertDialogContent size="sm">
                <AlertDialogHeader>
                    <AlertDialogTitle>
                        {t("provider.discardTitle")}
                    </AlertDialogTitle>
                    <AlertDialogDescription>
                        {t("provider.discardDesc")}
                    </AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                    <AlertDialogCancel>
                        {t("provider.keepEditing")}
                    </AlertDialogCancel>
                    <AlertDialogAction
                        variant="destructive"
                        onClick={onDiscard}
                    >
                        {t("provider.discard")}
                    </AlertDialogAction>
                </AlertDialogFooter>
            </AlertDialogContent>
        </AlertDialog>
    );
}
