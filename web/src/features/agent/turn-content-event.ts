import type { SessionEvent } from "@/gen/lemma/v1/agent_pb";

import { finishWebSearchBlock, startWebSearchBlock } from "./content-blocks";
import type { LiveStep } from "./turn-event-reducer";
import {
    appendToolOutputDelta,
    nextRunningToolStep,
    settleToolCall,
} from "./turn-step-transition";
import {
    appendToolCall,
    applyTextBlockDelta,
    applyThinkingBlockDelta,
    withBlocks,
} from "./ui-message";
import type { UiMessage } from "./ui-message";

/**
 * How a content event changes the streaming reply, and the live step it leaves
 * showing; an empty `extra` keeps the current step.
 */
export interface ContentEventPatch {
    apply: (item: UiMessage) => UiMessage;
    extra: (next: UiMessage) => { currentStep?: LiveStep };
}

/**
 * The patch a reply content event makes: text, thinking, tool call, or built-in
 * web search progress; other events make none.
 */
export function contentEventPatch(
    kind: NonNullable<SessionEvent["kind"]>,
    at: number | undefined,
): ContentEventPatch | undefined {
    switch (kind.case) {
        case "blockDelta": {
            const { blockIndex, part } = kind.value;
            switch (part.case) {
                case "text":
                    return {
                        apply: (it) =>
                            applyTextBlockDelta(
                                it,
                                blockIndex,
                                part.value.content,
                                at,
                            ),
                        extra: () => ({ currentStep: null }),
                    };
                case "thinking":
                    return {
                        apply: (it) =>
                            applyThinkingBlockDelta(
                                it,
                                blockIndex,
                                part.value.content,
                                at,
                            ),
                        extra: () => ({ currentStep: { kind: "thinking" } }),
                    };
                default:
                    return undefined;
            }
        }
        case "toolCallStarted":
            return {
                apply: (it) =>
                    appendToolCall(
                        it,
                        {
                            id: kind.value.callId,
                            name: kind.value.name,
                            arguments: kind.value.arguments,
                        },
                        at,
                    ),
                extra: () => ({
                    currentStep: { kind: "tool", name: kind.value.name },
                }),
            };
        case "toolCallUpdated":
            return {
                apply: (it) =>
                    appendToolOutputDelta(
                        it,
                        kind.value.callId,
                        kind.value.outputDelta,
                    ),
                extra: () => ({}),
            };
        case "toolCallFinished":
            return {
                apply: (it) => settleToolCall(it, kind.value, at),
                extra: (next) => ({ currentStep: nextRunningToolStep(next) }),
            };
        case "webSearchStarted":
            return {
                apply: (it) =>
                    withBlocks(
                        it,
                        startWebSearchBlock(it.blocks, kind.value, at),
                    ),
                extra: () => ({
                    currentStep: { kind: "tool", name: "web_search" },
                }),
            };
        case "webSearchFinished":
            return {
                apply: (it) =>
                    withBlocks(
                        it,
                        finishWebSearchBlock(it.blocks, kind.value, at),
                    ),
                extra: (next) => ({ currentStep: nextRunningToolStep(next) }),
            };
        default:
            return undefined;
    }
}
