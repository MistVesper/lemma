import { useTranslation } from "react-i18next";

import { ConfirmDialog } from "@/ui/composites/ConfirmDialog";

interface WorkspaceDeleteDialogProps {
    open: boolean;
    name: string;
    onConfirm: () => void;
    onClose: () => void;
}

/** Asks before workspace `name` is deleted with its files. */
export function WorkspaceDeleteDialog({
    open,
    name,
    onConfirm,
    onClose,
}: WorkspaceDeleteDialogProps) {
    const { t } = useTranslation();
    return (
        <ConfirmDialog
            open={open}
            onOpenChange={(nextOpen) => {
                if (!nextOpen) {
                    onClose();
                }
            }}
            title={t("session.deleteWorkspaceTitle", { name })}
            description={t("session.deleteWorkspaceDescription")}
            confirmLabel={t("common.delete")}
            cancelLabel={t("common.cancel")}
            tone="destructive"
            onConfirm={onConfirm}
        />
    );
}
