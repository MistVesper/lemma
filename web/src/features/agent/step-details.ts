import { MessageRole, MessageStatus } from "@/gen/lemma/v1/session_pb";
import type {
    Message,
    ThinkingBlock,
    ToolCallBlock,
    WebSearchBlock,
} from "@/gen/lemma/v1/session_pb";

import { epochMs, isSettled, messageText } from "./message-text";
import {
    nonEmptyString,
    parseJsonObject,
    parseToolOutput,
} from "./tool-output";
import type { DetailPayload, ToolCallRun } from "./tool-output";

/**
 * Timeline step derived from an assistant step's thinking, tool call, or
 * built-in web search; only thinking steps carry their interval.
 */
export interface TurnStep {
    id: string;
    kind: "thinking" | "tool";
    toolName?: string | undefined;
    argument: string;
    plainArgument: boolean;
    startedAt?: number | undefined;
    finishedAt?: number | undefined;
    via?: string | undefined;
    isError: boolean;
    selfHealed: boolean;
    state: "running" | "done";
    detail: DetailPayload;
}

const ARG_KEY: Partial<Record<string, "path" | "command" | "query" | "url">> = {
    read_file: "path",
    write_file: "path",
    bash: "command",
    web_search: "query",
    web_fetch: "url",
};

/** Extracts a concise display argument from a tool call's raw JSON arguments. */
export function formatToolArgument(name: string, rawArgs: string): string {
    const key = ARG_KEY[name];
    if (key === undefined) {
        return rawArgs;
    }
    const parsed = parseJsonObject(rawArgs);
    return parsed === null ? rawArgs : (nonEmptyString(parsed[key]) ?? rawArgs);
}

/**
 * Builds the timeline steps of a turn from its assistant steps and tool results
 * in block order. A tool call pairs with the result between its step and the
 * next one; it runs until that result settles or, without a result, while the
 * turn is `open`.
 */
export function buildTurnSteps(
    items: readonly Message[],
    open: boolean,
    searching: ReadonlySet<string>,
): TurnStep[] {
    const runs = items.flatMap((message, index) =>
        message.role === MessageRole.ASSISTANT
            ? [{ step: message, results: resultsAfter(items, index) }]
            : [],
    );
    const finalDone = runs.at(-1)?.step.status === MessageStatus.DONE;
    const steps: TurnStep[] = [];
    let failed: TurnStep[] = [];
    for (const [runIndex, { step, results }] of runs.entries()) {
        const laterStepDone = finalDone && runIndex < runs.length - 1;
        for (const [blockIndex, block] of step.blocks.entries()) {
            switch (block.kind.case) {
                case "thinking":
                    steps.push(
                        thinkingStep(step, block.kind.value, blockIndex),
                    );
                    break;
                case "webSearch":
                    steps.push(webSearchStep(block.kind.value, searching));
                    break;
                case "toolCall": {
                    const call = toolCallStep(
                        block.kind.value,
                        results.get(block.kind.value.id),
                        open,
                        laterStepDone,
                    );
                    if (call.state === "done" && !call.isError) {
                        for (const earlier of failed) {
                            earlier.selfHealed = true;
                        }
                        failed = [];
                    } else if (call.isError && !call.selfHealed) {
                        failed.push(call);
                    }
                    steps.push(call);
                    break;
                }
                default:
                    break;
            }
        }
    }
    return steps;
}

function resultsAfter(
    items: readonly Message[],
    stepIndex: number,
): Map<string | undefined, Message> {
    const results = new Map<string | undefined, Message>();
    for (const message of items.slice(stepIndex + 1)) {
        if (message.role === MessageRole.ASSISTANT) {
            break;
        }
        results.set(message.toolResult?.toolCallId, message);
    }
    return results;
}

function toolCallStep(
    call: ToolCallBlock,
    result: Message | undefined,
    open: boolean,
    laterStepDone: boolean,
): TurnStep {
    const running = result === undefined ? open : !isSettled(result);
    const run: ToolCallRun = {
        name: call.name,
        arguments: call.arguments,
        output: result === undefined ? "" : messageText(result),
        details: result?.toolResult?.details ?? "",
        isError: result?.toolResult?.isError ?? false,
        state: running ? "running" : "done",
    };
    const { argument, via, detail } = describeToolCall(run, result);
    return {
        id: call.id,
        kind: "tool",
        toolName: call.name,
        argument,
        plainArgument: call.name === "web_search",
        via,
        isError: run.isError,
        selfHealed: run.isError && laterStepDone,
        state: run.state,
        detail,
    };
}

interface DescribedToolCall {
    argument: string;
    via?: string | undefined;
    detail: DetailPayload;
}

const describedResults = new WeakMap<Message, DescribedToolCall>();

/**
 * The display argument and parsed output of `run`, parsed once per settled
 * `result` so turns rebuilt on every streamed frame reuse finished calls.
 */
function describeToolCall(
    run: ToolCallRun,
    result: Message | undefined,
): DescribedToolCall {
    const cached =
        result === undefined ? undefined : describedResults.get(result);
    if (cached !== undefined) {
        return cached;
    }
    const argument = formatToolArgument(run.name, run.arguments);
    const described = { argument, ...parseToolOutput(run, argument) };
    if (result !== undefined && run.state === "done") {
        describedResults.set(result, described);
    }
    return described;
}

function thinkingStep(
    step: Message,
    block: ThinkingBlock,
    blockIndex: number,
): TurnStep {
    return {
        id: `${step.id}:thinking:${blockIndex}`,
        kind: "thinking",
        argument: firstNonBlankLine(block.thinking),
        plainArgument: true,
        startedAt: epochMs(block.startedAt),
        finishedAt: epochMs(block.finishedAt),
        isError: false,
        selfHealed: false,
        state:
            !isSettled(step) && block.finishedAt === undefined
                ? "running"
                : "done",
        detail: { kind: "prose", text: block.thinking },
    };
}

function webSearchStep(
    block: WebSearchBlock,
    searching: ReadonlySet<string>,
): TurnStep {
    return {
        id: block.id,
        kind: "tool",
        toolName: "web_search",
        argument: block.query,
        plainArgument: true,
        isError: false,
        selfHealed: false,
        state: searching.has(block.id) ? "running" : "done",
        detail: { kind: "web", hits: block.sources },
    };
}

function firstNonBlankLine(text: string): string {
    for (let start = 0; ;) {
        const end = text.indexOf("\n", start);
        const line = text.slice(start, end < 0 ? undefined : end).trim();
        if (line !== "" || end < 0) {
            return line;
        }
        start = end + 1;
    }
}
