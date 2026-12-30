import CornerDownLeftIcon from "lucide-react/icons/corner-down-left";
import ListPlusIcon from "lucide-react/icons/list-plus";
import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { ComposerFrame } from "@/ui/composites/ComposerFrame";
import { IconButton } from "@/ui/composites/IconButton";
import { IconSwap } from "@/ui/composites/IconSwap";
import { isImeComposing } from "@/ui/lib/shortcut";
import { Button } from "@/ui/primitives/button";
import { Textarea } from "@/ui/primitives/textarea";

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
    /** Whether the user has to set up a model first, which the input states. */
    needsModel: boolean;
    footerStart: ReactNode;
    modelControl: ReactNode;
    dock?: ReactNode;
    runBar?: ReactNode;
    /** Present while this client does not control the session. */
    lock?: ComposerLock | undefined;
}

/**
 * Composer with an optional top dock, a collapsible `runBar`, an auto-growing
 * input, the `footerStart` controls, and the `modelControl` beside send; it
 * owns the per-session draft subscription so typing never re-renders the turn
 * stage, loads the engine-stored draft of `sessionKey`, and saves waiting
 * drafts when `sessionKey` changes or the composer unmounts. A `disabled`
 * composer blocks editing and sending; a composer with a `lock` shows the
 * stored draft dimmed, keeps `runBar` usable, and focuses the input once the
 * control it asked for arrives.
 */
export function SessionComposer({
    sessionKey,
    onSubmit,
    onSteer,
    streaming,
    focusTrigger,
    disabled,
    needsModel,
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
    const placeholder = needsModel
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
        <ComposerFrame
            dock={dock}
            status={runBar}
            input={
                <Textarea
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
                />
            }
            footerStart={footerStart}
            footerEnd={
                <>
                    {streaming && onSteer !== undefined && sendAllowed && (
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
                    <IconButton
                        label={
                            streaming ? t("agent.followUp") : t("session.send")
                        }
                        variant="default"
                        shape="pill"
                        disabled={!sendAllowed}
                        onClick={() => onSubmit?.(trimmed)}
                    >
                        <IconSwap
                            icon={<CornerDownLeftIcon />}
                            alternate={<ListPlusIcon />}
                            swapped={streaming}
                        />
                    </IconButton>
                </>
            }
            overlay={
                lock === undefined ? undefined : (
                    <ComposerLockOverlay {...lock} />
                )
            }
        />
    );
}
