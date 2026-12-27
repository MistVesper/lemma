import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { Button, cn, CornerDownLeftIcon, isImeComposing } from "@/ui";

import { useActiveSessionStore } from "../store";
import { ComposerLockOverlay } from "./ComposerLockOverlay";
import type { ComposerLock } from "./ComposerLockOverlay";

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
    /** Present while this client does not control the session. */
    lock?: ComposerLock | undefined;
}

/**
 * 768px composer with an optional top dock, a collapsible `runBar`, an
 * auto-growing input, the `footerStart` controls, and the `modelControl` beside
 * send; it owns the per-session draft subscription so typing never re-renders
 * the turn stage, loads the engine-stored draft of `sessionKey`, and saves
 * waiting drafts when `sessionKey` changes or the composer unmounts. A
 * `disabled` composer blocks editing and sending, and without `onSubmit` it
 * states that no model is available; a composer with a `lock` shows the stored
 * draft dimmed, keeps `runBar` usable, and focuses the input once the control
 * it asked for arrives.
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
    lock,
}: SessionComposerProps) {
    const { t } = useTranslation();
    const draft = useActiveSessionStore(
        (state) => state.drafts[sessionKey] ?? "",
    );
    const setDraft = useActiveSessionStore((state) => state.setDraft);
    const [isComposing, setIsComposing] = useState(false);
    const textareaRef = useRef<HTMLTextAreaElement>(null);
    const prevFocusTriggerRef = useRef(focusTrigger);
    const isLocked = lock !== undefined;
    const isTakingControl = lock?.takingControl === true;
    const wasTakingControlRef = useRef(isTakingControl);
    const trimmed = draft.trim();
    const sendAllowed = trimmed !== "" && !disabled;
    const placeholder =
        disabled && onSubmit === undefined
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

    useEffect(() => {
        if (wasTakingControlRef.current && !isLocked) {
            textareaRef.current?.focus();
        }
        wasTakingControlRef.current = isTakingControl;
    }, [isLocked, isTakingControl]);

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
        <div className="w-full max-w-192 overflow-hidden rounded-xl border border-border bg-surface shadow-raised has-[textarea:focus-visible]:outline-hidden contrast-more:has-[textarea:focus-visible]:outline-2 contrast-more:has-[textarea:focus-visible]:outline-offset-2 contrast-more:has-[textarea:focus-visible]:outline-text contrast-more:has-[textarea:focus-visible]:outline-solid">
            <div
                className="grid-collapse"
                data-open={dock !== undefined}
                inert={dock === undefined}
            >
                <div>
                    {dock !== undefined && (
                        <div className="border-b border-border bg-surface-low px-3.5 py-2">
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
            <div className="relative">
                <div
                    className={cn(
                        "transition-opacity duration-fast",
                        isLocked && "opacity-50",
                    )}
                    inert={isLocked}
                >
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
                        className="block field-sizing-content max-h-48 min-h-14 w-full resize-none bg-transparent px-3.5 pt-3 pb-1.5 text-reading text-text outline-none placeholder:text-text-tertiary disabled:cursor-not-allowed disabled:opacity-50"
                    />
                    <div className="flex flex-wrap items-center gap-x-2 gap-y-1 px-2.5 pb-2">
                        <div className="flex min-w-0 flex-auto flex-wrap items-center gap-1">
                            {footerStart}
                        </div>
                        <div className="ml-auto flex shrink-0 items-center gap-1.5">
                            {streaming &&
                                onSteer !== undefined &&
                                sendAllowed && (
                                    <Button
                                        type="button"
                                        variant="ghost"
                                        size="xs"
                                        shape="pill"
                                        onClick={() => onSteer(trimmed)}
                                    >
                                        {t("agent.steer")}
                                    </Button>
                                )}
                            {modelControl}
                            <Button
                                type="button"
                                size="icon-sm"
                                shape="pill"
                                aria-label={
                                    streaming
                                        ? t("agent.followUp")
                                        : t("session.send")
                                }
                                disabled={!sendAllowed}
                                onClick={() => onSubmit?.(trimmed)}
                            >
                                <CornerDownLeftIcon />
                            </Button>
                        </div>
                    </div>
                </div>
                {lock !== undefined && <ComposerLockOverlay {...lock} />}
            </div>
        </div>
    );
}
