import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { Button, CornerDownLeftIcon, isImeComposing } from "@/ui";

import { useActiveSessionStore } from "../store";

interface SessionComposerProps {
    sessionKey: string;
    onSubmit?: ((trimmedText: string) => void) | undefined;
    onSteer?: ((trimmedText: string) => void) | undefined;
    streaming: boolean;
    focusTrigger?: number | undefined;
    disabled: boolean;
    footerStart: ReactNode;
    modelControl: ReactNode;
    dock?: ReactNode;
    runBar?: ReactNode;
}

/**
 * 680px composer with an optional top dock, a collapsible `runBar`, an
 * auto-growing input, the `footerStart` controls, and the `modelControl` beside
 * send; it owns the per-session draft subscription so typing never re-renders
 * the turn stage, loads the engine-stored draft of `sessionKey`, and saves
 * waiting drafts when `sessionKey` changes or the composer unmounts. A
 * `disabled` composer has no model to send to.
 */
export function SessionComposer({
    sessionKey,
    onSubmit,
    onSteer,
    streaming,
    focusTrigger,
    disabled,
    footerStart,
    modelControl,
    dock,
    runBar,
}: SessionComposerProps) {
    const { t } = useTranslation();
    const draft = useActiveSessionStore(
        (state) => state.drafts[sessionKey] ?? "",
    );
    const setDraft = useActiveSessionStore((state) => state.setDraft);
    const [isComposing, setIsComposing] = useState(false);
    const textareaRef = useRef<HTMLTextAreaElement>(null);
    const prevFocusTriggerRef = useRef(focusTrigger);
    const trimmed = draft.trim();
    const sendAllowed = trimmed !== "" && !disabled;
    const placeholder = disabled
        ? t("session.noModelPlaceholder")
        : t("session.inputPlaceholder");

    useEffect(() => {
        const store = useActiveSessionStore.getState();
        void store.loadDraft(sessionKey);
        return store.flushDrafts;
    }, [sessionKey]);

    useEffect(() => {
        if (
            focusTrigger !== undefined &&
            focusTrigger !== prevFocusTriggerRef.current
        ) {
            prevFocusTriggerRef.current = focusTrigger;
            textareaRef.current?.focus();
        }
    }, [focusTrigger]);

    const handleKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
        if (
            event.key === "Enter" &&
            !event.shiftKey &&
            !isComposing &&
            !isImeComposing(event.nativeEvent)
        ) {
            event.preventDefault();
            if (sendAllowed) {
                onSubmit?.(trimmed);
            }
        }
    };

    return (
        <div className="w-full max-w-170 overflow-hidden rounded-lg border border-input bg-surface shadow-raised transition-colors duration-fast focus-within:border-brand/70">
            <div
                className="grid-collapse"
                data-open={dock !== undefined}
                inert={dock === undefined}
            >
                <div>
                    {dock !== undefined && (
                        <div className="border-b border-border bg-muted/60 px-3.5 py-2">
                            {dock}
                        </div>
                    )}
                </div>
            </div>
            <div
                className="grid-collapse"
                data-open={runBar !== undefined}
                inert={runBar === undefined}
            >
                <div>{runBar}</div>
            </div>
            <textarea
                ref={textareaRef}
                value={draft}
                onChange={(event) =>
                    setDraft(sessionKey, event.currentTarget.value)
                }
                onKeyDown={handleKeyDown}
                onCompositionStart={() => setIsComposing(true)}
                onCompositionEnd={() => setIsComposing(false)}
                placeholder={placeholder}
                aria-label={placeholder}
                disabled={disabled}
                className="block field-sizing-content max-h-48 min-h-14 w-full resize-none bg-transparent px-3.5 pt-3 pb-1.5 text-reading text-foreground outline-none placeholder:text-subtle-foreground disabled:cursor-not-allowed disabled:opacity-50"
            />
            <div className="flex items-center justify-between gap-2 px-2.5 pb-2">
                <div className="flex min-w-0 flex-1 items-center gap-1">
                    {footerStart}
                </div>
                <div className="flex shrink-0 items-center gap-1.5">
                    {streaming && onSteer !== undefined && sendAllowed && (
                        <Button
                            type="button"
                            variant="ghost"
                            size="xs"
                            onClick={() => onSteer(trimmed)}
                        >
                            {t("agent.steer")}
                        </Button>
                    )}
                    {modelControl}
                    <Button
                        type="button"
                        size="icon-sm"
                        aria-label={
                            streaming ? t("agent.followUp") : t("session.send")
                        }
                        disabled={!sendAllowed}
                        onClick={() => onSubmit?.(trimmed)}
                    >
                        <CornerDownLeftIcon />
                    </Button>
                </div>
            </div>
        </div>
    );
}
