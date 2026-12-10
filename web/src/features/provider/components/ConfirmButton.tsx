import { Button } from "@lemma/ui";
import { useState } from "react";

interface ConfirmButtonProps {
    label: string;
    confirmLabel: string;
    onConfirm: () => void;
}

/**
 * Ghost button that arms on the first click and runs `onConfirm` on the second;
 * blur or Escape disarms it.
 */
export function ConfirmButton({
    label,
    confirmLabel,
    onConfirm,
}: ConfirmButtonProps) {
    const [confirming, setConfirming] = useState(false);
    return (
        <Button
            type="button"
            variant={confirming ? "destructive" : "ghost"}
            size="sm"
            onClick={() => {
                if (!confirming) {
                    setConfirming(true);
                    return;
                }
                setConfirming(false);
                onConfirm();
            }}
            onBlur={() => setConfirming(false)}
            onKeyDown={(e) => {
                if (e.key === "Escape") {
                    e.preventDefault();
                    setConfirming(false);
                }
            }}
        >
            {confirming ? confirmLabel : label}
        </Button>
    );
}
