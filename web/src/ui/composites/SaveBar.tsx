import { Button } from "@/ui/primitives/button";

interface SaveBarProps {
    message: string;
    saveLabel: string;
    cancelLabel: string;
    busy: boolean;
    onSave: () => void;
    onCancel: () => void;
}

/** Bar under a form with pending changes, holding its cancel and save actions. */
export function SaveBar({
    message,
    saveLabel,
    cancelLabel,
    busy,
    onSave,
    onCancel,
}: SaveBarProps) {
    return (
        <div
            data-slot="save-bar"
            className="flex animate-in items-center justify-between gap-4 rounded-xl border border-border bg-surface py-2 pr-2 pl-4 text-small text-text-secondary shadow-raised duration-fast ease-enter fade-in slide-in-from-top-1"
        >
            <span>{message}</span>
            <div className="flex gap-2">
                <Button
                    type="button"
                    variant="outline"
                    disabled={busy}
                    onClick={onCancel}
                >
                    {cancelLabel}
                </Button>
                <Button
                    type="button"
                    disabled={busy}
                    onClick={onSave}
                >
                    {saveLabel}
                </Button>
            </div>
        </div>
    );
}
