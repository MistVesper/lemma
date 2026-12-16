import type { SessionEvent } from "@/gen/lemma/v1/agent_pb";

import {
    appendTextDelta,
    appendThinkingDelta,
    BLOCK_SEPARATOR,
    closeOpenThinkingBlocks,
    finishWebSearchBlock,
    startWebSearchBlock,
    thinkingBounds,
} from "./content-blocks";
import type { UiContentBlock } from "./content-blocks";
import type { LiveStep } from "./turn-event-slice";
import {
    appendToolOutputDelta,
    nextRunningToolStep,
} from "./turn-step-transition";
import { withBlocks } from "./ui-message";
import type { UiMessage, UiToolCall } from "./ui-message";

export type ContentEventKind = Extract<
    NonNullable<SessionEvent["kind"]>,
    {
        case:
            | "blockDelta"
            | "toolCallStarted"
            | "toolCallUpdated"
            | "webSearchStarted"
            | "webSearchFinished";
    }
>;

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
 * web search progress.
 */
export function contentEventPatch(
    kind: ContentEventKind,
    at: number | undefined,
): ContentEventPatch | undefined {
    switch (kind.case) {
        case "blockDelta": {
            const { blockIndex, part } = kind.value;
            switch (part.case) {
                case "text":
                    return {
                        apply: (it) =>
                            withTextDelta(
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
                            withThinkingDelta(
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
                    startToolCall(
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
    }
}

/**
 * `item` with text `delta` appended at `blockIndex`; a delta to the last text
 * block extends `content` without rejoining the earlier blocks.
 */
function withTextDelta(
    item: UiMessage,
    blockIndex: number,
    delta: string,
    at: number | undefined,
): UiMessage {
    const blocks = appendTextDelta(item.blocks, blockIndex, delta, at);
    const content = extendedSummary(
        item.blocks,
        blocks,
        blockIndex,
        "text",
        item.content,
        delta,
    );
    return content === undefined
        ? withBlocks(item, blocks)
        : { ...item, blocks, content, ...thinkingBounds(blocks) };
}

/**
 * `item` with thinking `delta` appended at `blockIndex`; a delta to the last
 * thinking block extends `thinking` without rejoining the earlier blocks.
 */
function withThinkingDelta(
    item: UiMessage,
    blockIndex: number,
    delta: string,
    at: number | undefined,
): UiMessage {
    const blocks = appendThinkingDelta(item.blocks, blockIndex, delta, at);
    const thinking = extendedSummary(
        item.blocks,
        blocks,
        blockIndex,
        "thinking",
        item.thinking,
        delta,
    );
    return thinking === undefined
        ? withBlocks(item, blocks)
        : { ...item, blocks, thinking, ...thinkingBounds(blocks) };
}

/**
 * `summary` after `delta` landed at `blockIndex`, or undefined when the delta
 * extended a block before the last one of `kind`; a delta that started a block
 * appended it after every existing block.
 */
function extendedSummary(
    before: readonly UiContentBlock[],
    after: readonly UiContentBlock[],
    blockIndex: number,
    kind: "text" | "thinking",
    summary: string,
    delta: string,
): string | undefined {
    const last = before.findLastIndex((block) => block.kind === kind);
    if (after.length > before.length) {
        return last < 0 ? delta : `${summary}${BLOCK_SEPARATOR}${delta}`;
    }
    return blockIndex === last ? summary + delta : undefined;
}

function startToolCall(
    item: UiMessage,
    call: { id: string; name: string; arguments: string },
    at: number | undefined,
): UiMessage {
    const closed = closeOpenThinkingBlocks(item.blocks, at);
    const hasBlock = closed.some(
        (b) => b.kind === "tool_call" && b.id === call.id,
    );
    const blocks: UiContentBlock[] = hasBlock
        ? closed
        : [
              ...closed,
              {
                  kind: "tool_call",
                  id: call.id,
                  name: call.name,
                  arguments: call.arguments,
              },
          ];
    const hasEntry = item.toolCalls.some((tc) => tc.id === call.id);
    const toolCalls: UiToolCall[] = hasEntry
        ? item.toolCalls.map((tc) =>
              tc.id === call.id
                  ? {
                        ...tc,
                        name: call.name,
                        arguments: call.arguments,
                        state: "running",
                        startedAt: tc.startedAt ?? at,
                    }
                  : tc,
          )
        : [
              ...item.toolCalls,
              {
                  id: call.id,
                  name: call.name,
                  arguments: call.arguments,
                  output: "",
                  details: "",
                  isError: false,
                  state: "running",
                  startedAt: at,
              },
          ];
    return { ...withBlocks(item, blocks), toolCalls };
}
