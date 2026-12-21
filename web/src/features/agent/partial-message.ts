import { create } from "@bufbuild/protobuf";
import type { Timestamp } from "@bufbuild/protobuf/wkt";

import type {
    BlockDelta,
    StepStarted,
    ToolCallStarted,
} from "@/gen/lemma/v1/agent_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";
import {
    ContentBlockSchema,
    MessageRole,
    MessageSchema,
} from "@/gen/lemma/v1/session_pb";
import type {
    ContentBlock,
    Message,
    MessageStatus,
    ThinkingBlock,
    WebSearchSource,
} from "@/gen/lemma/v1/session_pb";

/** A user message whose only block is the text `content`. */
export function userMessage(
    id: string,
    parentId: string | undefined,
    content: string,
    createdAt: Timestamp | undefined,
): Message {
    return create(MessageSchema, {
        id,
        parentId,
        role: MessageRole.USER,
        blocks: [textBlock(content)],
        createdAt,
    });
}

/** The empty assistant step that `step` opens. */
export function assistantStep(
    step: StepStarted,
    createdAt: Timestamp | undefined,
): Message {
    return create(MessageSchema, {
        id: step.messageId,
        parentId: step.parentId,
        role: MessageRole.ASSISTANT,
        providerId: step.providerId,
        model: step.model,
        createdAt,
    });
}

/**
 * The tool result of running `call` under `parentId`, keyed
 * `tool-call:<callId>` until the engine settles it under its own ID.
 */
export function runningToolResult(
    call: ToolCallStarted,
    parentId: string | undefined,
    startedAt: Timestamp | undefined,
): Message {
    return create(MessageSchema, {
        id: `tool-call:${call.callId}`,
        parentId,
        role: MessageRole.TOOL,
        createdAt: startedAt,
        toolResult: { toolCallId: call.callId, toolName: call.name, startedAt },
    });
}

/**
 * The assistant message that records how a turn ended after `parentId` when the
 * turn holds no assistant step to carry the outcome.
 */
export function outcomeMessage(
    parentId: string,
    status: MessageStatus,
    failure: Failure | undefined,
    createdAt: Timestamp | undefined,
): Message {
    return create(MessageSchema, {
        id: `${parentId}:outcome`,
        parentId,
        role: MessageRole.ASSISTANT,
        status,
        failure,
        createdAt,
    });
}

/**
 * `message` with the streamed text or thinking `delta` appended to the block at
 * its visible index, or to a new block when that index holds another kind; the
 * delta closes the other open thinking blocks at `at`.
 */
export function withBlockDelta(
    message: Message,
    delta: BlockDelta,
    at: Timestamp | undefined,
): Message {
    const { blockIndex, part } = delta;
    switch (part.case) {
        case "text": {
            const blocks = closeThinking(message.blocks, at, -1);
            const existing = blocks[blockIndex];
            if (existing?.kind.case === "text") {
                blocks[blockIndex] = textBlock(
                    existing.kind.value.text + part.value.content,
                );
            } else {
                blocks.push(textBlock(part.value.content));
            }
            return { ...message, blocks };
        }
        case "thinking": {
            const blocks = closeThinking(message.blocks, at, blockIndex);
            const existing = blocks[blockIndex];
            if (existing?.kind.case === "thinking") {
                const value = existing.kind.value;
                blocks[blockIndex] = thinkingBlock({
                    ...value,
                    thinking: value.thinking + part.value.content,
                });
            } else {
                blocks.push(
                    thinkingBlock({
                        thinking: part.value.content,
                        startedAt: at,
                    }),
                );
            }
            return { ...message, blocks };
        }
        default:
            return message;
    }
}

/**
 * `message` with built-in web search `search.id` started or finished: an empty
 * query keeps the known one, and absent `sources` keep the cited pages so far.
 * The search closes the open thinking blocks at `at`.
 */
export function withWebSearch(
    message: Message,
    search: { id: string; query: string; sources?: WebSearchSource[] },
    at: Timestamp | undefined,
): Message {
    const blocks = closeThinking(message.blocks, at, -1);
    const index = blocks.findIndex(
        (block) =>
            block.kind.case === "webSearch" &&
            block.kind.value.id === search.id,
    );
    const known = blocks[index]?.kind;
    const existing = known?.case === "webSearch" ? known.value : undefined;
    const block = create(ContentBlockSchema, {
        kind: {
            case: "webSearch",
            value: {
                id: search.id,
                query:
                    search.query === "" && existing !== undefined
                        ? existing.query
                        : search.query,
                sources: search.sources ?? existing?.sources ?? [],
            },
        },
    });
    if (existing === undefined) {
        blocks.push(block);
    } else {
        blocks[index] = block;
    }
    return { ...message, blocks };
}

/** Running tool result `message` with `delta` appended to its output. */
export function withToolOutput(message: Message, delta: string): Message {
    const output = message.blocks[0]?.kind;
    const text = output?.case === "text" ? output.value.text : "";
    return { ...message, blocks: [textBlock(text + delta)] };
}

/**
 * `message` settled locally with `status` and `failure`, its open thinking
 * blocks closed at `at`; an unchanged message keeps its identity.
 */
export function withStatus(
    message: Message,
    status: MessageStatus,
    failure: Failure | undefined,
    at: Timestamp | undefined,
): Message {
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
    at: Timestamp | undefined,
    keepIndex: number,
): ContentBlock[] {
    return blocks.map((block, index) =>
        block.kind.case === "thinking" &&
        index !== keepIndex &&
        block.kind.value.finishedAt === undefined
            ? thinkingBlock({ ...block.kind.value, finishedAt: at })
            : block,
    );
}

function textBlock(text: string): ContentBlock {
    return create(ContentBlockSchema, {
        kind: { case: "text", value: { text } },
    });
}

function thinkingBlock(
    value: Pick<ThinkingBlock, "thinking" | "startedAt" | "finishedAt">,
): ContentBlock {
    return create(ContentBlockSchema, { kind: { case: "thinking", value } });
}
