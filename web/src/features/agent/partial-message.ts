import type { BlockDelta } from "@/gen/wire/BlockDelta";
import type { ContentBlock } from "@/gen/wire/ContentBlock";
import type { MessageStatus } from "@/gen/wire/MessageStatus";
import type { StepStart } from "@/gen/wire/StepStart";
import type { ToolCallStart } from "@/gen/wire/ToolCallStart";
import type { WebSearchSource } from "@/gen/wire/WebSearchSource";
import type { ClientFailure } from "@/rpc/errors";

import type { ClientMessage } from "./client-message";

/** A user message whose only block is the text `content`. */
export function userMessage(
    id: string,
    parentId: string | undefined,
    content: string,
    createdAt: number,
): ClientMessage {
    return {
        id,
        parentId,
        role: "user",
        blocks: [{ case: "text", value: content }],
        status: "unspecified",
        createdAt,
        contentFiltered: false,
    };
}

/** The empty assistant step that `step` opens. */
export function assistantStep(
    step: StepStart,
    createdAt: number,
): ClientMessage {
    return {
        id: step.messageId,
        parentId: step.parentId,
        role: "assistant",
        blocks: [],
        providerId: step.providerId,
        model: step.model,
        status: "unspecified",
        createdAt,
        contentFiltered: false,
    };
}

/**
 * The tool result of running `call` under `parentId`, keyed
 * `tool-call:<callId>` until the engine settles it under its own ID.
 */
export function runningToolResult(
    call: ToolCallStart,
    parentId: string | undefined,
    startedAt: number,
): ClientMessage {
    return {
        id: `tool-call:${call.callId}`,
        parentId,
        role: "tool",
        blocks: [],
        status: "unspecified",
        createdAt: startedAt,
        toolResult: {
            toolCallId: call.callId,
            toolName: call.name,
            isError: false,
            startedAt,
        },
        contentFiltered: false,
    };
}

/**
 * The assistant message that records how a turn ended after `parentId` when the
 * turn holds no assistant step to carry the outcome.
 */
export function outcomeMessage(
    parentId: string,
    status: MessageStatus,
    failure: ClientFailure | undefined,
    createdAt: number,
): ClientMessage {
    return {
        id: `${parentId}:outcome`,
        parentId,
        role: "assistant",
        blocks: [],
        status,
        createdAt,
        failure,
        contentFiltered: false,
    };
}

/**
 * `message` with the streamed text `delta` appended to the block at its index,
 * or to a new block when that index holds another kind; the delta closes the
 * open thinking blocks at `at`.
 */
export function withTextDelta(
    message: ClientMessage,
    { blockIndex, content }: BlockDelta,
    at: number,
): ClientMessage {
    const blocks = closeThinking(message.blocks, at, -1);
    const existing = blocks[blockIndex];
    if (existing?.case === "text") {
        blocks[blockIndex] = { case: "text", value: existing.value + content };
    } else {
        blocks.push({ case: "text", value: content });
    }
    return { ...message, blocks };
}

/**
 * `message` with the streamed thinking `delta` appended to the block at its
 * index, or to a new block when that index holds another kind; the delta closes
 * the other open thinking blocks at `at`.
 */
export function withThinkingDelta(
    message: ClientMessage,
    { blockIndex, content }: BlockDelta,
    at: number,
): ClientMessage {
    const blocks = closeThinking(message.blocks, at, blockIndex);
    const existing = blocks[blockIndex];
    if (existing?.case === "thinking") {
        const { value } = existing;
        blocks[blockIndex] = {
            case: "thinking",
            value: { ...value, thinking: value.thinking + content },
        };
    } else {
        blocks.push({
            case: "thinking",
            value: { thinking: content, startedAt: at },
        });
    }
    return { ...message, blocks };
}

/**
 * `message` with built-in web search `search.id` started or finished: an empty
 * query keeps the known one, and absent `sources` keep the cited pages so far.
 * The search closes the open thinking blocks at `at`.
 */
export function withWebSearch(
    message: ClientMessage,
    search: { id: string; query: string; sources?: WebSearchSource[] },
    at: number,
): ClientMessage {
    const blocks = closeThinking(message.blocks, at, -1);
    const index = blocks.findIndex(
        (block) => block.case === "webSearch" && block.value.id === search.id,
    );
    const known = blocks[index];
    const existing = known?.case === "webSearch" ? known.value : undefined;
    const block: ContentBlock = {
        case: "webSearch",
        value: {
            id: search.id,
            query:
                search.query === "" && existing !== undefined
                    ? existing.query
                    : search.query,
            sources: search.sources ?? existing?.sources ?? [],
        },
    };
    if (existing === undefined) {
        blocks.push(block);
    } else {
        blocks[index] = block;
    }
    return { ...message, blocks };
}

/** Running tool result `message` with `delta` appended to its output. */
export function withToolOutput(
    message: ClientMessage,
    delta: string,
): ClientMessage {
    const [output] = message.blocks;
    const text = output?.case === "text" ? output.value : "";
    return { ...message, blocks: [{ case: "text", value: text + delta }] };
}

/**
 * `message` settled locally with `status` and `failure`, its open thinking
 * blocks closed at `at`; an unchanged message keeps its identity.
 */
export function withStatus(
    message: ClientMessage,
    status: MessageStatus,
    failure: ClientFailure | undefined,
    at: number,
): ClientMessage {
    const blocks = closeThinking(message.blocks, at, -1);
    if (
        message.status === status &&
        message.failure === failure &&
        blocks.every((block, index) => block === message.blocks[index])
    ) {
        return message;
    }
    return { ...message, status, failure, blocks };
}

function closeThinking(
    blocks: readonly ContentBlock[],
    at: number,
    keepIndex: number,
): ContentBlock[] {
    return blocks.map((block, index) =>
        block.case === "thinking" &&
        index !== keepIndex &&
        block.value.finishedAt === undefined
            ? { case: "thinking", value: { ...block.value, finishedAt: at } }
            : block,
    );
}
