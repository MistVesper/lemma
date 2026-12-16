import type { TFunction } from "i18next";

import { formatDuration } from "@/ui";

import type { UiContentBlock } from "./content-blocks";
import {
    lastPathSegment,
    nonEmptyString,
    parseJsonObject,
    parseToolOutput,
} from "./tool-output";
import type { DetailPayload } from "./tool-output";
import type { UiMessage, UiToolCall } from "./ui-message";

/** Timeline step derived from an assistant item's thinking or tool call. */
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
 * Builds structured timeline steps and detail payloads in exact interleaved
 * block order across a turn.
 */
export function buildTurnSteps(assistantSteps: UiMessage[]): TurnStep[] {
    const orderedCalls = assistantSteps.flatMap((step) =>
        step.blocks.flatMap((block) =>
            block.kind === "tool_call" ? [resolveToolCall(step, block)] : [],
        ),
    );
    const finalStatus = assistantSteps.at(-1)?.status;
    const steps: TurnStep[] = [];
    let callCursor = 0;

    for (const [stepIndex, item] of assistantSteps.entries()) {
        for (const [blockIndex, block] of item.blocks.entries()) {
            if (block.kind === "thinking") {
                steps.push(thinkingStep(item, block, blockIndex));
            } else if (block.kind === "tool_call") {
                const call = resolveToolCall(item, block);
                const hasLaterSuccess =
                    (stepIndex < assistantSteps.length - 1 &&
                        finalStatus === "done") ||
                    orderedCalls
                        .slice(callCursor + 1)
                        .some(
                            (later) => later.state === "done" && !later.isError,
                        );
                const { argument, via, detail } = describeToolCall(call);
                steps.push({
                    id: call.id,
                    kind: "tool",
                    toolName: call.name,
                    argument,
                    plainArgument: call.name === "web_search",
                    startedAt: call.startedAt,
                    finishedAt: call.finishedAt,
                    via,
                    isError: call.isError,
                    selfHealed: call.isError && hasLaterSuccess,
                    state: call.state,
                    detail,
                });
                callCursor += 1;
            } else if (block.kind === "web_search") {
                steps.push({
                    id: block.id,
                    kind: "tool",
                    toolName: "web_search",
                    argument: block.query,
                    plainArgument: true,
                    startedAt: block.startedAt,
                    finishedAt: block.finishedAt,
                    isError: false,
                    selfHealed: false,
                    state:
                        item.status === "streaming" && block.state === "running"
                            ? "running"
                            : "done",
                    detail: { kind: "web", hits: block.sources },
                });
            }
        }
    }
    return steps;
}

function resolveToolCall(
    item: UiMessage,
    block: Extract<UiContentBlock, { kind: "tool_call" }>,
): UiToolCall {
    return (
        item.toolCalls.find((tc) => tc.id === block.id) ?? {
            id: block.id,
            name: block.name,
            arguments: block.arguments,
            output: "",
            details: "",
            isError: false,
            state: "done",
        }
    );
}

const describedToolCalls = new WeakMap<
    UiToolCall,
    { argument: string; via?: string | undefined; detail: DetailPayload }
>();

/**
 * The display argument and parsed output of `call`, parsed once per call object
 * so steps rebuilt on every streamed frame reuse unchanged calls.
 */
function describeToolCall(call: UiToolCall): {
    argument: string;
    via?: string | undefined;
    detail: DetailPayload;
} {
    const cached = describedToolCalls.get(call);
    if (cached !== undefined) {
        return cached;
    }
    const argument = formatToolArgument(call.name, call.arguments);
    const described = { argument, ...parseToolOutput(call, argument) };
    describedToolCalls.set(call, described);
    return described;
}

function thinkingStep(
    item: UiMessage,
    block: Extract<UiContentBlock, { kind: "thinking" }>,
    blockIndex: number,
): TurnStep {
    const argument = firstNonBlankLine(block.thinking);
    const state =
        item.status === "streaming" && block.finishedAt === undefined
            ? "running"
            : "done";
    return {
        id: `${item.id}:thinking:${blockIndex}`,
        kind: "thinking",
        argument,
        plainArgument: true,
        startedAt: block.startedAt,
        finishedAt: block.finishedAt,
        isError: false,
        selfHealed: false,
        state,
        detail: { kind: "prose", text: block.thinking },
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

/** Localized short verb badge for a timeline step or detail-pane header. */
export function stepVerb(step: TurnStep, t: TFunction): string {
    if (step.kind === "thinking") {
        return t("agent.thinking");
    }
    switch (step.toolName) {
        case "read_file":
            return t("agent.verbRead");
        case "write_file":
            return t("agent.verbWrite");
        case "bash":
            return t("agent.verbBash");
        case "web_search":
            return t("agent.verbSearch");
        case "web_fetch":
            return t("agent.verbFetch");
        default:
            return step.toolName ?? "";
    }
}

/**
 * Summary line for a collapsed step timeline: thinking state first, then each
 * distinct tool summary.
 */
export function buildStepsSummary(steps: TurnStep[], t: TFunction): string {
    const parts: string[] = [];
    let thinkingMs = 0;
    let hasThinkingDuration = false;
    let hasThinking = false;
    let thinkingRunning = false;

    for (const step of steps) {
        if (step.kind === "thinking") {
            hasThinking = true;
            if (step.state === "running") {
                thinkingRunning = true;
            }
            if (step.startedAt !== undefined && step.finishedAt !== undefined) {
                hasThinkingDuration = true;
                thinkingMs += Math.max(0, step.finishedAt - step.startedAt);
            }
            continue;
        }
        const label = summarizeToolStep(step, t);
        if (label !== "" && !parts.includes(label)) {
            parts.push(label);
        }
    }

    if (hasThinking) {
        const thinkingLabel = thinkingRunning
            ? t("agent.thinkingInProgress")
            : hasThinkingDuration
              ? t("agent.thoughtDuration", {
                    duration: formatDuration(thinkingMs),
                })
              : t("agent.thinking");
        parts.unshift(thinkingLabel);
    }

    return parts.length > 0
        ? parts.join(" · ")
        : t("agent.stepCount", { count: steps.length });
}

function summarizeToolStep(step: TurnStep, t: TFunction): string {
    switch (step.toolName) {
        case "read_file":
            return t("agent.summaryRead", {
                target:
                    step.argument === ""
                        ? "read_file"
                        : lastPathSegment(step.argument),
            });
        case "write_file":
            return t("agent.summaryWrote", {
                target:
                    step.argument === ""
                        ? "write_file"
                        : lastPathSegment(step.argument),
            });
        case "bash":
            return t("agent.summaryRan", {
                target: step.argument === "" ? "bash" : step.argument,
            });
        case "web_search":
            return t("agent.summarySearchedWeb");
        case "web_fetch":
            return t("agent.summaryFetchedWeb");
        default:
            return step.toolName ?? "";
    }
}
