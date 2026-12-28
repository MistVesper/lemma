import { useEffect, useEffectEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import { useBlocker, useInRouterContext } from "react-router";
import type { Blocker } from "react-router";

import type { UnsavedEdits } from "@/ui/hooks/useUnsavedGuard";

import { ConfirmDialog } from "./ConfirmDialog";

interface UnsavedChangesGuardProps {
    /** The edits that leaving the form could lose. */
    edits: UnsavedEdits;
    /** Names the edits that would be lost. */
    description: string;
    /** The leave that waits for the user's answer. */
    pendingLeave?: (() => void) | null;
    /** Called once the user has answered for `pendingLeave`. */
    onSettle?: () => void;
}

/**
 * Saves the edits of a form before a route change when the form is under a
 * router, and asks before edits that cannot be saved are lost to it or to a
 * pending leave. Closing the page or the desktop window starts the save and
 * lets the browser ask.
 */
export function UnsavedChangesGuard({
    edits,
    description,
    pendingLeave = null,
    onSettle,
}: UnsavedChangesGuardProps) {
    const inRouter = useInRouterContext();
    const holdUnload = useEffectEvent((event: BeforeUnloadEvent) => {
        if (edits.exist()) {
            void edits.save();
            event.preventDefault();
        }
    });

    useEffect(() => {
        const handleBeforeUnload = (event: BeforeUnloadEvent) =>
            holdUnload(event);
        window.addEventListener("beforeunload", handleBeforeUnload);
        return () =>
            window.removeEventListener("beforeunload", handleBeforeUnload);
    }, []);

    return (
        <>
            {inRouter && (
                <RouteChangeGuard
                    edits={edits}
                    description={description}
                />
            )}
            <DiscardChangesDialog
                open={pendingLeave !== null}
                description={description}
                onKeep={() => onSettle?.()}
                onDiscard={() => {
                    onSettle?.();
                    edits.discard();
                    pendingLeave?.();
                }}
            />
        </>
    );
}

function RouteChangeGuard({
    edits,
    description,
}: Pick<UnsavedChangesGuardProps, "edits" | "description">) {
    const blocker = useBlocker(() => edits.exist());
    const [refused, setRefused] = useState<Blocker | null>(null);
    const save = useEffectEvent(() => edits.save());

    useEffect(() => {
        if (blocker.state !== "blocked") {
            return;
        }
        let waiting = true;
        const saveThenProceed = async () => {
            const saved = await save();
            if (!waiting) {
                return;
            }
            if (saved) {
                blocker.proceed();
            } else {
                setRefused(blocker);
            }
        };
        void saveThenProceed();
        return () => {
            waiting = false;
        };
    }, [blocker]);

    return (
        <DiscardChangesDialog
            open={blocker.state === "blocked" && refused === blocker}
            description={description}
            onKeep={() => blocker.reset?.()}
            onDiscard={() => {
                edits.discard();
                blocker.proceed?.();
            }}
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
        <ConfirmDialog
            open={open}
            onOpenChange={onKeep}
            title={t("provider.discardTitle")}
            description={description}
            confirmLabel={t("provider.discard")}
            cancelLabel={t("provider.keepEditing")}
            tone="destructive"
            onConfirm={onDiscard}
        />
    );
}
