import { useState } from "react";
import { useTranslation } from "react-i18next";

import { ConfirmDialog } from "@/ui/composites/ConfirmDialog";
import { Button } from "@/ui/primitives/button";

interface ConfirmedActionProps {
    label: string;
    title: string;
    description: string;
    tone: "default" | "destructive";
    onConfirm: () => void;
}

/** Button that runs `onConfirm` once the dialog it opens is confirmed. */
export function ConfirmedAction({
    label,
    title,
    description,
    tone,
    onConfirm,
}: ConfirmedActionProps) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);

    return (
        <>
            <Button
                type="button"
                variant={tone === "destructive" ? "destructive" : "ghost"}
                size="sm"
                onClick={() => setOpen(true)}
            >
                {label}
            </Button>
            <ConfirmDialog
                open={open}
                onOpenChange={setOpen}
                title={title}
                description={description}
                confirmLabel={label}
                cancelLabel={t("common.cancel")}
                tone={tone}
                onConfirm={() => {
                    setOpen(false);
                    onConfirm();
                }}
            />
        </>
    );
}
