import type { TFunction } from "i18next";

import type { ConversationTurn, TurnStoreSlice } from "./active-path";
import type { ComposerDockState } from "./components/ComposerDock";
import type { ModelSelection } from "./useModelSelection";

/** Resolves the top composer dock state for rewind or failed-turn retry. */
export function resolveComposerDock(input: {
    streaming: boolean;
    hasRewind: boolean;
    lastTurn: ConversationTurn | undefined;
    model: ModelSelection | null;
    onRestore: () => void;
    onRetry: (
        selection: ModelSelection,
        content: string,
        parentId: string,
    ) => void;
    onSwitchModel: () => void;
}): ComposerDockState | undefined {
    if (input.hasRewind) {
        return { kind: "rewind", onRestore: input.onRestore };
    }
    const lastTurn = input.lastTurn;
    const lastReply = lastTurn?.finalReply;
    if (
        input.streaming ||
        lastTurn === undefined ||
        lastReply?.status !== "error"
    ) {
        return;
    }
    return {
        kind: "error",
        error: lastReply.error,
        retryModel: input.model?.model ?? lastReply.model,
        onRetry: () =>
            input.onRetry(
                input.model ?? {
                    providerId: lastReply.providerId,
                    model: lastReply.model,
                },
                lastTurn.userMessage.content,
                lastTurn.userMessage.parentId ?? "",
            ),
        onSwitchModel: input.onSwitchModel,
    };
}

/**
 * Computes the composer's live running status bar state while a turn is
 * streaming.
 */
export function runningComposerStatus(
    session: Pick<
        TurnStoreSlice,
        | "streaming"
        | "reconnecting"
        | "currentStep"
        | "queuedInputs"
        | "turnStartedAtMs"
    >,
    onStop: () => void,
    t: TFunction,
) {
    if (!session.streaming) {
        return;
    }
    const stepLabel = session.reconnecting
        ? t("agent.reconnecting")
        : session.currentStep?.kind === "tool"
          ? t("agent.runningTool", { name: session.currentStep.name })
          : t("agent.thinkingInProgress");
    return {
        stepLabel,
        queuedCount: session.queuedInputs.length,
        startedAtMs: session.turnStartedAtMs ?? undefined,
        warn: session.reconnecting,
        onStop,
    };
}
