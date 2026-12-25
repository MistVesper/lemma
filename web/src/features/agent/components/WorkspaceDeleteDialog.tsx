import { useTranslation } from "react-i18next";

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

interface WorkspaceDeleteDialogProps {
    name: string;
    onConfirm: () => void;
    onClose: () => void;
}

/** Asks before workspace `name` is deleted with its files. */
export function WorkspaceDeleteDialog({
    name,
    onConfirm,
    onClose,
}: WorkspaceDeleteDialogProps) {
    const { t } = useTranslation();
    return (
        <AlertDialog
            open
            onOpenChange={onClose}
        >
            <AlertDialogContent size="sm">
                <AlertDialogHeader>
                    <AlertDialogTitle>
                        <span className="wrap-anywhere">
                            {t("session.deleteWorkspaceTitle", { name })}
                        </span>
                    </AlertDialogTitle>
                    <AlertDialogDescription>
                        {t("session.deleteWorkspaceDescription")}
                    </AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                    <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
                    <AlertDialogAction
                        variant="destructive"
                        onClick={onConfirm}
                    >
                        {t("session.delete")}
                    </AlertDialogAction>
                </AlertDialogFooter>
            </AlertDialogContent>
        </AlertDialog>
    );
}
