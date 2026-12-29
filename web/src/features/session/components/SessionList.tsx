import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ClientFailure } from "@/gen/surface/ClientFailure";
import type { Session } from "@/gen/wire/Session";
import {
    failureDetail,
    fieldViolationTexts,
    formFailureTexts,
} from "@/i18n/failure-text";
import { toFailure } from "@/rpc/errors";
import { FailureLines } from "@/store/failure-notice";
import { showFailureTextToast, showFailureToast } from "@/store/failure-toast";
import { ConfirmDialog } from "@/ui/composites/ConfirmDialog";
import { Button } from "@/ui/primitives/button";
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from "@/ui/primitives/dialog";
import { FieldError } from "@/ui/primitives/field";
import { Input } from "@/ui/primitives/input";

import { useSessionStore } from "../store";
import { SessionGroups } from "./SessionGroups";

interface SessionListProps {
    activeSessionId?: string | undefined;
    activeNewDirectory?: string | undefined;
    isNewSessionView?: boolean | undefined;
    onSelectSession: (id: string) => void;
    onNewInDirectory?: ((directories: string[]) => void) | undefined;
    onSessionDeleted?: ((id: string) => void) | undefined;
}

function selectInput(el: HTMLInputElement | null) {
    el?.focus();
    el?.select();
}

interface RenameDialogState {
    session: Session;
    open: boolean;
    version: number;
}

function RenameSessionForm({
    open,
    session,
    onClose,
    onConfirm,
}: {
    open: boolean;
    session: Session;
    onClose: () => void;
    onConfirm: (id: string, title: string) => Promise<void>;
}) {
    const { t } = useTranslation();
    const [title, setTitle] = useState(session.title);
    const [failure, setFailure] = useState<ClientFailure | undefined>(
        undefined,
    );
    const trimmed = title.trim();
    const titleLines =
        failure === undefined
            ? []
            : fieldViolationTexts(failure, "session_title", t);

    const submit = async () => {
        if (!open) {
            return;
        }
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
                const unbound = formFailureTexts(next, ["session_title"], t);
                if (unbound.length > 0) {
                    showFailureTextToast(next, unbound.join("\n"), t);
                }
            }
        }
    };

    return (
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
                        detail={failureDetail(failure)}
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
    );
}

function RenameSessionDialog({
    open,
    session,
    formKey,
    onClose,
    onConfirm,
}: {
    open: boolean;
    session: Session | null;
    formKey: number;
    onClose: () => void;
    onConfirm: (id: string, title: string) => Promise<void>;
}) {
    const { t } = useTranslation();

    return (
        <Dialog
            open={open}
            onOpenChange={(nextOpen) => {
                if (!nextOpen) {
                    onClose();
                }
            }}
        >
            <DialogContent closeLabel={t("common.close")}>
                {session !== null && (
                    <RenameSessionForm
                        key={formKey}
                        open={open}
                        session={session}
                        onClose={onClose}
                        onConfirm={onConfirm}
                    />
                )}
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
    const [renameDialog, setRenameDialog] = useState<RenameDialogState | null>(
        null,
    );
    const [pendingDeleteId, setPendingDeleteId] = useState<string | null>(null);

    const closeRename = () =>
        setRenameDialog((current) =>
            current === null ? null : { ...current, open: false },
        );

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
                onRequestRename={(session) =>
                    setRenameDialog((current) => ({
                        session,
                        open: true,
                        version: (current?.version ?? 0) + 1,
                    }))
                }
                onDeleteSession={setPendingDeleteId}
            />
            <RenameSessionDialog
                open={renameDialog?.open === true}
                session={renameDialog?.session ?? null}
                formKey={renameDialog?.version ?? 0}
                onClose={closeRename}
                onConfirm={(id, title) =>
                    useSessionStore.getState().rename(id, title)
                }
            />
            <ConfirmDialog
                open={pendingDeleteId !== null}
                onOpenChange={() => setPendingDeleteId(null)}
                title={t("session.deleteTitle")}
                description={t("session.deleteDescription")}
                confirmLabel={t("common.delete")}
                cancelLabel={t("common.cancel")}
                tone="destructive"
                onConfirm={() => {
                    if (pendingDeleteId !== null) {
                        const deletingId = pendingDeleteId;
                        setPendingDeleteId(null);
                        void runAction(async () => {
                            await useSessionStore.getState().delete(deletingId);
                            onSessionDeleted?.(deletingId);
                        });
                    }
                }}
            />
        </>
    );
}
