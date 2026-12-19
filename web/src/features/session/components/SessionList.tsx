import { useState } from "react";
import { useTranslation } from "react-i18next";

import { FieldViolation_Field } from "@/gen/lemma/v1/errors_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";
import type { Session } from "@/gen/lemma/v1/session_pb";
import { fieldViolationTexts, formFailureTexts } from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { FailureLines } from "@/store/failure-notice";
import { showFailureTextToast, showFailureToast } from "@/store/failure-toast";
import {
    AlertDialog,
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
    Button,
    Dialog,
    DialogClose,
    DialogContent,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    FieldError,
    Input,
} from "@/ui";

import { useSessionStore } from "../store";
import { SessionGroups } from "./SessionGroups";

export interface SessionListProps {
    activeSessionId?: string | undefined;
    activeNewDirectory?: string | undefined;
    isNewSessionView?: boolean | undefined;
    onSelectSession: (id: string) => void;
    onNewInDirectory?: ((directory: string | undefined) => void) | undefined;
    onSessionDeleted?: ((id: string) => void) | undefined;
}

function selectInput(el: HTMLInputElement | null) {
    el?.focus();
    el?.select();
}

function RenameSessionDialog({
    session,
    onClose,
    onConfirm,
}: {
    session: Session;
    onClose: () => void;
    onConfirm: (id: string, title: string) => Promise<void>;
}) {
    const { t } = useTranslation();
    const [title, setTitle] = useState(session.title);
    const [failure, setFailure] = useState<Failure | undefined>(undefined);
    const trimmed = title.trim();
    const titleLines =
        failure === undefined
            ? []
            : fieldViolationTexts(
                  failure,
                  FieldViolation_Field.SESSION_TITLE,
                  t,
              );

    const submit = async () => {
        if (trimmed === session.title) {
            onClose();
            return;
        }
        try {
            await onConfirm(session.id, trimmed);
            onClose();
        } catch (cause) {
            const next = toFailure(cause);
            setFailure(next);
            if (next !== undefined) {
                const unbound = formFailureTexts(
                    next,
                    [FieldViolation_Field.SESSION_TITLE],
                    t,
                );
                if (unbound.length > 0) {
                    showFailureTextToast(next, unbound.join("\n"), t);
                }
            }
        }
    };

    return (
        <Dialog
            open
            onOpenChange={onClose}
        >
            <DialogContent closeLabel={t("common.close")}>
                <form
                    className="flex flex-col gap-4"
                    onSubmit={(e) => {
                        e.preventDefault();
                        void submit();
                    }}
                >
                    <DialogHeader>
                        <DialogTitle>{t("session.rename")}</DialogTitle>
                    </DialogHeader>
                    <Input
                        ref={selectInput}
                        aria-label={t("session.rename")}
                        value={title}
                        onChange={(e) => setTitle(e.target.value)}
                        aria-invalid={titleLines.length > 0}
                    />
                    {failure !== undefined && titleLines.length > 0 && (
                        <FieldError>
                            <FailureLines
                                lines={titleLines}
                                detail={failure.detail}
                                t={t}
                            />
                        </FieldError>
                    )}
                    <DialogFooter>
                        <DialogClose
                            render={
                                <Button
                                    type="button"
                                    variant="outline"
                                />
                            }
                        >
                            {t("common.cancel")}
                        </DialogClose>
                        <Button type="submit">{t("common.save")}</Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}

/**
 * Store-backed directory-grouped session list with rename dialog and confirmed
 * deletion.
 */
export function SessionList({
    activeSessionId,
    activeNewDirectory,
    isNewSessionView = false,
    onSelectSession,
    onNewInDirectory,
    onSessionDeleted,
}: SessionListProps) {
    const { t } = useTranslation();
    const [pendingRename, setPendingRename] = useState<Session | null>(null);
    const [pendingDeleteId, setPendingDeleteId] = useState<string | null>(null);

    const runAction = async (action: () => Promise<void>) => {
        try {
            await action();
        } catch (e) {
            showFailureToast(e, t);
        }
    };

    return (
        <>
            <SessionGroups
                activeSessionId={activeSessionId}
                activeNewDirectory={activeNewDirectory}
                isNewSessionView={isNewSessionView}
                onOpenSession={onSelectSession}
                onNewInDirectory={onNewInDirectory}
                onRequestRename={setPendingRename}
                onDeleteSession={setPendingDeleteId}
            />
            {pendingRename !== null && (
                <RenameSessionDialog
                    key={pendingRename.id}
                    session={pendingRename}
                    onClose={() => setPendingRename(null)}
                    onConfirm={(id, title) =>
                        useSessionStore.getState().rename(id, title)
                    }
                />
            )}
            <AlertDialog
                open={pendingDeleteId !== null}
                onOpenChange={() => {
                    setPendingDeleteId(null);
                }}
            >
                <AlertDialogContent size="sm">
                    <AlertDialogHeader>
                        <AlertDialogTitle>
                            {t("session.deleteTitle")}
                        </AlertDialogTitle>
                        <AlertDialogDescription>
                            {t("session.deleteDescription")}
                        </AlertDialogDescription>
                    </AlertDialogHeader>
                    <AlertDialogFooter>
                        <AlertDialogCancel>
                            {t("common.cancel")}
                        </AlertDialogCancel>
                        <AlertDialogAction
                            variant="destructive"
                            onClick={() => {
                                if (pendingDeleteId !== null) {
                                    const deletingId = pendingDeleteId;
                                    setPendingDeleteId(null);
                                    void runAction(async () => {
                                        await useSessionStore
                                            .getState()
                                            .delete(deletingId);
                                        onSessionDeleted?.(deletingId);
                                    });
                                }
                            }}
                        >
                            {t("session.delete")}
                        </AlertDialogAction>
                    </AlertDialogFooter>
                </AlertDialogContent>
            </AlertDialog>
        </>
    );
}
