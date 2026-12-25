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
} from "../primitives/alert-dialog";

interface UnsavedChangesGuardProps {
    /** Whether leaving the form would lose edits. */
    unsaved: boolean;
    /** Names the edits that would be lost. */
    description: string;
    /** The leave that waits for the user's answer. */
    pendingLeave?: (() => void) | null;
    /** Called once the user has answered for `pendingLeave`. */
    onSettle?: () => void;
}

/**
 * Asks before unsaved edits are lost to a pending leave, to a route change when
 * the form is under a router, or to closing the page or the desktop window.
 */
export function UnsavedChangesGuard({
    unsaved,
    description,
    pendingLeave = null,
    onSettle,
}: UnsavedChangesGuardProps) {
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
            {inRouter && (
                <RouteChangeGuard
                    unsaved={unsaved}
                    description={description}
                />
            )}
            <DiscardChangesDialog
                open={pendingLeave !== null}
                description={description}
                onKeep={() => onSettle?.()}
                onDiscard={() => {
                    onSettle?.();
                    pendingLeave?.();
                }}
            />
        </>
    );
}

function RouteChangeGuard({
    unsaved,
    description,
}: Pick<UnsavedChangesGuardProps, "unsaved" | "description">) {
    const blocker = useBlocker(unsaved);

    return (
        <DiscardChangesDialog
            open={blocker.state === "blocked"}
            description={description}
            onKeep={() => blocker.reset?.()}
            onDiscard={() => blocker.proceed?.()}
        />
    );
}

function DiscardChangesDialog({
    open,
    description,
    onKeep,
    onDiscard,
}: {
    open: boolean;
    description: string;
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
                        {description}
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
