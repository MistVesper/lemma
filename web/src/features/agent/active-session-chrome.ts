import type { TFunction } from "i18next";

import type { ComposerDockState } from "./components/ComposerDock";
import { replyState } from "./conversation";
import type { ConversationTurn } from "./conversation";
import type { LiveState } from "./live-state";
import { epochMs, messageText } from "./message-text";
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
        lastReply === undefined ||
        replyState(lastTurn) !== "error"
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
                messageText(lastTurn.userMessage),
                lastTurn.userMessage.parentId ?? "",
            ),
        onSwitchModel: input.onSwitchModel,
    };
}

/**
 * The composer's running status bar while a run is watched: the first running
 * tool of the live turn, the queued inputs, and the live turn's start.
 */
export function runningComposerStatus(
    live: LiveState | null,
    liveTurn: ConversationTurn | null,
    onStop: () => void,
    t: TFunction,
) {
    if (live === null) {
        return;
    }
    const tool = liveTurn?.steps.find(
        (step) => step.kind === "tool" && step.state === "running",
    );
    const stepLabel = live.reconnecting
        ? t("agent.reconnecting")
        : tool === undefined
          ? t("agent.thinkingInProgress")
          : t("agent.runningTool", { name: tool.toolName });
    return {
        stepLabel,
        queuedCount: live.queued.length,
        startedAtMs: epochMs(liveTurn?.userMessage.createdAt),
        warn: live.reconnecting,
        onStop,
    };
}
