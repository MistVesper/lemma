import { timestampDate } from "@bufbuild/protobuf/wkt";
import type { Timestamp } from "@bufbuild/protobuf/wkt";

import { MessageStatus } from "@/gen/lemma/v1/session_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";

import {
    appendTextDelta,
    appendThinkingDelta,
    closeOpenThinkingBlocks,
    deriveBlockSummary,
} from "./content-blocks";
import type { UiContentBlock } from "./content-blocks";

export type { UiContentBlock };

export interface UiToolCall {
    id: string;
    name: string;
    arguments: string;
    output: string;
    details: string;
    isError: boolean;
    state: "running" | "done";
    startedAt?: number | undefined;
    finishedAt?: number | undefined;
}

export interface UiToolResult {
    toolCallId: string;
    toolName: string;
    isError: boolean;
    details: string;
    startedAt?: number | undefined;
    finishedAt?: number | undefined;
}

export interface UiMessage {
    id: string;
    parentId?: string | undefined;
    role: "user" | "assistant" | "tool";
    blocks: UiContentBlock[];
    content: string;
    thinking: string;
    status: "streaming" | "done" | "aborted" | "error";
    providerId: string;
    model: string;
    toolCalls: UiToolCall[];
    toolResult?: UiToolResult | undefined;
    thinkingStartedAt?: number | undefined;
    thinkingFinishedAt?: number | undefined;
    createdAtMs?: number | undefined;
    label?: string | undefined;
    error?: string | undefined;
}

/** True when an assistant reply has produced no reasoning, text, or tool call. */
export function isBlankReply(item: UiMessage): boolean {
    return item.blocks.length === 0 && item.content === "";
}

/** Updates `item` with a text block delta at `blockIndex`. */
export function applyTextBlockDelta(
    item: UiMessage,
    blockIndex: number,
    delta: string,
    at: number | undefined,
): UiMessage {
    return withBlocks(
        item,
        appendTextDelta(item.blocks, blockIndex, delta, at),
    );
}

/** Updates `item` with a thinking block delta at `blockIndex`. */
export function applyThinkingBlockDelta(
    item: UiMessage,
    blockIndex: number,
    delta: string,
    at: number | undefined,
): UiMessage {
    return withBlocks(
        item,
        appendThinkingDelta(item.blocks, blockIndex, delta, at),
    );
}

/**
 * Appends a started tool call block and running execution entry, closing open
 * thinking blocks.
 */
export function appendToolCall(
    item: UiMessage,
    call: { id: string; name: string; arguments: string },
    at: number | undefined,
): UiMessage {
    const blocks: UiContentBlock[] = [
        ...closeOpenThinkingBlocks(item.blocks, at),
        {
            kind: "tool_call",
            id: call.id,
            name: call.name,
            arguments: call.arguments,
        },
    ];
    return {
        ...withBlocks(item, blocks),
        toolCalls: [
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
        ],
    };
}

/**
 * Marks a streaming assistant message settled and closes any open thinking
 * interval.
 */
export function settleStreamingMessage(
    item: UiMessage,
    status: UiMessage["status"],
    at: number | undefined,
    patch: Partial<UiMessage> = {},
): UiMessage {
    return {
        ...withBlocks(item, closeOpenThinkingBlocks(item.blocks, at)),
        status,
        ...patch,
    };
}

/** Maps a stored message to its UI message. */
export function toUiMessage(m: Message): UiMessage {
    const blocks: UiContentBlock[] = [];
    const toolCalls: UiToolCall[] = [];
    for (const block of m.blocks) {
        switch (block.kind.case) {
            case "text":
                blocks.push({ kind: "text", text: block.kind.value.text });
                break;
            case "thinking":
                blocks.push({
                    kind: "thinking",
                    thinking: block.kind.value.thinking,
                    startedAt: epochMillis(block.kind.value.startedAt),
                    finishedAt: epochMillis(block.kind.value.finishedAt),
                });
                break;
            case "toolCall":
                blocks.push({
                    kind: "tool_call",
                    id: block.kind.value.id,
                    name: block.kind.value.name,
                    arguments: block.kind.value.arguments,
                });
                toolCalls.push({
                    id: block.kind.value.id,
                    name: block.kind.value.name,
                    arguments: block.kind.value.arguments,
                    output: "",
                    details: "",
                    isError: false,
                    state: "done",
                });
                break;
            case "webSearch":
                blocks.push({
                    kind: "web_search",
                    id: block.kind.value.id,
                    query: block.kind.value.query,
                    sources: block.kind.value.sources.map(
                        ({ title, url, snippet }) => ({ title, url, snippet }),
                    ),
                    state: "done",
                });
                break;
            default:
                break;
        }
    }
    return {
        id: m.id,
        parentId:
            m.parentId === undefined || m.parentId === ""
                ? undefined
                : m.parentId,
        role:
            m.role === "user"
                ? "user"
                : m.role === "tool"
                  ? "tool"
                  : "assistant",
        blocks,
        ...deriveBlockSummary(blocks),
        status: statusFromProto(m.status),
        providerId: m.providerId,
        model: m.model,
        toolCalls,
        toolResult:
            m.toolResult === undefined || m.toolResult.toolCallId === ""
                ? undefined
                : {
                      toolCallId: m.toolResult.toolCallId,
                      toolName: m.toolResult.toolName,
                      isError: m.toolResult.isError,
                      details: m.toolResult.details,
                      startedAt: epochMillis(m.toolResult.startedAt),
                      finishedAt: epochMillis(m.toolResult.finishedAt),
                  },
        createdAtMs: epochMillis(m.createdAt),
        label: m.label === undefined || m.label === "" ? undefined : m.label,
        error: m.error === "" ? undefined : m.error,
    };
}

/** Folds tool-result messages into the assistant items that called them. */
export function hydrateToolResults(items: UiMessage[]): UiMessage[] {
    const resultByCallId = new Map<
        string,
        { output: string; result: UiToolResult }
    >();
    for (const entry of items) {
        if (entry.role === "tool" && entry.toolResult !== undefined) {
            resultByCallId.set(entry.toolResult.toolCallId, {
                output: entry.content,
                result: entry.toolResult,
            });
        }
    }
    return items.map((entry) => {
        if (entry.role !== "assistant" || entry.toolCalls.length === 0) {
            return entry;
        }
        return {
            ...entry,
            toolCalls: entry.toolCalls.map((tc) => {
                const match = resultByCallId.get(tc.id);
                if (match === undefined) {
                    return tc;
                }
                return {
                    ...tc,
                    output: match.output,
                    details: match.result.details,
                    isError: match.result.isError,
                    startedAt: match.result.startedAt,
                    finishedAt: match.result.finishedAt,
                    state: "done",
                };
            }),
        };
    });
}

/** `item` with `blocks` and the text and thinking they derive. */
export function withBlocks(
    item: UiMessage,
    blocks: UiContentBlock[],
): UiMessage {
    return { ...item, blocks, ...deriveBlockSummary(blocks) };
}

function epochMillis(value: Timestamp | undefined): number | undefined {
    return value === undefined ? undefined : timestampDate(value).getTime();
}

function statusFromProto(s: MessageStatus): UiMessage["status"] {
    switch (s) {
        case MessageStatus.ABORTED:
            return "aborted";
        case MessageStatus.ERROR:
            return "error";
        default:
            return "done";
    }
}
