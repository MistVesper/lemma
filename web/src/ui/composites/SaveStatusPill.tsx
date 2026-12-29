import CircleAlertIcon from "lucide-react/icons/circle-exclamation-point";
import { useState } from "react";
import type { ReactNode } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";

import { useSaveStatusSlot } from "@/ui/hooks/useSaveStatusSlot";
import { cn } from "@/ui/lib/cn";
import { Button } from "@/ui/primitives/button";
import { DrawnCheck } from "@/ui/primitives/drawn-check";
import {
    Popover,
    PopoverContent,
    PopoverTitle,
    PopoverTrigger,
} from "@/ui/primitives/popover";
import { Spinner } from "@/ui/primitives/spinner";

type SaveState = "idle" | "saving" | "saved" | "failed";

interface SaveStatusPillProps {
    state: SaveState;
    /**
     * Whether a retry can succeed without an edit; the fields that refuse one
     * announce it themselves.
     */
    retryable: boolean;
    onRetry: () => void;
    onRevert: () => void;
    /** Why the saves failed. */
    children: ReactNode;
}

/** The state on screen, which stays while the pill leaves. */
interface Shown {
    state: SaveState;
    layer: Exclude<SaveState, "idle">;
    /** Whether the pill was hidden before, so the layers switch unseen. */
    appearing: boolean;
    /** How often `saved` was entered; each entry draws its check again. */
    checks: number;
}

const LAYER = "swap-layer group-data-appearing/save-status:transition-none!";

/**
 * Floating status of the automatic saves of a page, at the top center of the
 * enclosing `SaveStatusHost`, or of the nearest positioned ancestor without
 * one. A failure is a button that opens its reasons in `children`, a retry
 * while `retryable`, and a way back to the stored values.
 */
export function SaveStatusPill({
    state,
    retryable,
    onRetry,
    onRevert,
    children,
}: SaveStatusPillProps) {
    const { t } = useTranslation();
    const slot = useSaveStatusSlot();
    const [open, setOpen] = useState(false);
    const [shown, setShown] = useState<Shown>({
        state,
        layer: state === "idle" ? "saving" : state,
        appearing: true,
        checks: 0,
    });
    if (shown.state !== state) {
        setShown({
            state,
            layer: state === "idle" ? shown.layer : state,
            appearing: shown.state === "idle",
            checks: shown.checks + (state === "saved" ? 1 : 0),
        });
        setOpen(false);
    }
    const failed = state === "failed";
    const act = (action: () => void) => () => {
        setOpen(false);
        action();
    };

    const pill = (
        <div
            data-slot="save-status"
            data-state={state}
            data-appearing={shown.appearing ? "" : undefined}
            className="group/save-status pointer-events-none absolute top-3 left-1/2 z-30 -translate-x-1/2"
        >
            <output className="sr-only">
                {state === "saved" && t("common.saved")}
                {failed && retryable && t("common.saveFailed")}
            </output>
            <div
                data-slot="save-status-pill"
                data-hidden={state === "idle" ? "" : undefined}
                className="grid h-8 rounded-full border border-outline bg-surface-high shadow-overlay transition-[opacity,translate,scale] duration-base ease-enter data-hidden:-translate-y-2 data-hidden:scale-97 data-hidden:opacity-0 motion-reduce:transition-none"
            >
                <span
                    aria-hidden="true"
                    className={LAYER}
                    data-on={shown.layer === "saving"}
                >
                    <span className="flex items-center gap-1.5 px-3.5 text-small text-text-secondary">
                        <Spinner className="size-3.5" />
                        {t("common.saving")}
                    </span>
                </span>
                <span
                    aria-hidden="true"
                    className={LAYER}
                    data-on={shown.layer === "saved"}
                >
                    <span className="flex items-center gap-1.5 px-3.5 text-small font-medium text-success">
                        <DrawnCheck
                            key={shown.checks}
                            className="size-3.5"
                        />
                        {t("common.saved")}
                    </span>
                </span>
                <span
                    aria-hidden={!failed}
                    inert={!failed}
                    className={cn(LAYER, "place-items-stretch")}
                    data-on={shown.layer === "failed"}
                >
                    <Popover
                        open={open && failed}
                        onOpenChange={setOpen}
                    >
                        <PopoverTrigger className="pointer-events-auto flex items-center justify-center gap-1.5 rounded-full px-3.5 text-small font-medium text-danger transition-colors duration-fast ease-enter hover:bg-hover focus-visible:bg-hover focus-visible:outline-hidden active:bg-selected data-popup-open:bg-hover motion-reduce:transition-none contrast-more:focus-visible:outline-2 contrast-more:focus-visible:outline-offset-2 contrast-more:focus-visible:outline-text contrast-more:focus-visible:outline-solid">
                            <CircleAlertIcon
                                aria-hidden="true"
                                className="size-3.5"
                            />
                            {t("common.saveFailed")}
                        </PopoverTrigger>
                        <PopoverContent
                            side="bottom"
                            sideOffset={8}
                            className="flex w-80 max-w-[calc(100vw-2rem)] flex-col gap-4 p-4"
                        >
                            <PopoverTitle>
                                {t("common.saveFailed")}
                            </PopoverTitle>
                            <div className="flex flex-col gap-2 text-small text-text-secondary">
                                {children}
                            </div>
                            <div className="flex justify-end gap-2">
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="sm"
                                    onClick={act(onRevert)}
                                >
                                    {t("common.revertChanges")}
                                </Button>
                                {retryable && (
                                    <Button
                                        type="button"
                                        size="sm"
                                        onClick={act(onRetry)}
                                    >
                                        {t("common.retry")}
                                    </Button>
                                )}
                            </div>
                        </PopoverContent>
                    </Popover>
                </span>
            </div>
        </div>
    );
    return slot === null ? pill : createPortal(pill, slot);
}
