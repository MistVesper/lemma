import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { timestampFromMs } from "@bufbuild/protobuf/wkt";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { FailureSchema, Unavailable_Reason } from "@/gen/lemma/v1/errors_pb";
import type { Failure } from "@/gen/lemma/v1/errors_pb";
import {
    MessageRole,
    MessageSchema,
    MessageStatus,
} from "@/gen/lemma/v1/session_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";

import type { ConversationTurn } from "../conversation";
import type { TurnStep } from "../step-details";
import { TurnView } from "./TurnView";

type BlockInit = NonNullable<
    MessageInitShape<typeof MessageSchema>["blocks"]
>[number];

const STATUS = {
    done: MessageStatus.DONE,
    aborted: MessageStatus.ABORTED,
    error: MessageStatus.ERROR,
    streaming: MessageStatus.UNSPECIFIED,
};

const paragraphText =
    (text: string) =>
    (_content: string, element: Element | null): boolean =>
        element?.tagName === "P" && element.textContent === text;

const baseItem = (
    id: string,
    role: "user" | "assistant",
    patch: {
        content?: string;
        status?: keyof typeof STATUS;
        model?: string;
        createdAtMs?: number;
        thinkingFinishedMs?: number;
        failure?: Failure;
        contentFiltered?: boolean;
    } = {},
): Message => {
    const blocks: BlockInit[] = [];
    if (patch.thinkingFinishedMs !== undefined) {
        blocks.push({
            kind: {
                case: "thinking",
                value: {
                    thinking: "plan",
                    finishedAt: timestampFromMs(patch.thinkingFinishedMs),
                },
            },
        });
    }
    if (patch.content !== undefined && patch.content !== "") {
        blocks.push({ kind: { case: "text", value: { text: patch.content } } });
    }
    return create(MessageSchema, {
        id,
        role: role === "user" ? MessageRole.USER : MessageRole.ASSISTANT,
        status: STATUS[patch.status ?? "done"],
        providerId: role === "assistant" ? "p1" : "",
        model: patch.model ?? (role === "assistant" ? "m1" : ""),
        blocks,
        contentFiltered: patch.contentFiltered ?? false,
        ...(patch.failure === undefined ? {} : { failure: patch.failure }),
        ...(patch.createdAtMs === undefined
            ? {}
            : { createdAt: timestampFromMs(patch.createdAtMs) }),
    });
};

const makeStep = (patch: Partial<TurnStep>): TurnStep => ({
    id: "s1",
    kind: "tool",
    toolName: "bash",
    argument: "ls",
    plainArgument: false,
    isError: false,
    selfHealed: false,
    state: "done",
    detail: { kind: "output", text: "ok" },
    ...patch,
});

it("renders TurnView summaries, step variants, settled actions, streaming, aborted, and empty reply branches", async () => {
    const user = userEvent.setup();
    const onInspectStep = vi.fn<(step: TurnStep) => void>();
    const onInspectCode = vi.fn<(code: string, language: string) => void>();
    const onRegenerate =
        vi.fn<(turn: ConversationTurn, reply: Message) => void>();

    const multiToolTurn: ConversationTurn = {
        id: "t1",
        userMessage: baseItem("u1", "user", {
            content: "Check project",
            createdAtMs: 1000,
        }),
        finalReply: baseItem("a1", "assistant", {
            content: "All done",
            model: "gpt-5",
            createdAtMs: 9000,
            thinkingFinishedMs: 3400,
        }),
        steps: [
            makeStep({
                id: "s-think-empty",
                kind: "thinking",
                argument: "",
                plainArgument: true,
                detail: { kind: "prose", text: "" },
            }),
            makeStep({ id: "s-read", toolName: "read_file", argument: "" }),
            makeStep({
                id: "s-write",
                toolName: "write_file",
                argument: "src/out.ts",
            }),
            makeStep({
                id: "s-write-empty",
                toolName: "write_file",
                argument: "",
            }),
            makeStep({
                id: "s-bash-empty",
                toolName: "bash",
                argument: "",
                isError: true,
            }),
            makeStep({
                id: "s-search-1",
                toolName: "web_search",
                argument: "q",
                plainArgument: true,
                via: "tavily",
            }),
            makeStep({
                id: "s-search-2",
                toolName: "web_search",
                argument: "q2",
                plainArgument: true,
            }),
            makeStep({
                id: "s-fetch",
                toolName: "web_fetch",
                argument: "https://example.com",
            }),
            makeStep({
                id: "s-custom",
                toolName: "custom_tool",
                argument: "arg",
            }),
        ],
        open: false,
    };

    const { rerender } = render(
        <TurnView
            turn={multiToolTurn}
            activePaneStepId="s-read"
            onInspectStep={onInspectStep}
            onInspectCode={onInspectCode}
            onRegenerate={onRegenerate}
        />,
    );
    expect(screen.getByText("gpt-5 · 2.4s")).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Regenerate" }));
    expect(onRegenerate).toHaveBeenCalledWith(
        multiToolTurn,
        multiToolTurn.finalReply,
    );
    const summaryBtn = screen.getByRole("button", {
        name: /Thought · read read_file · wrote out\.ts · wrote write_file · ran bash · searched the web · fetched page · custom_tool/u,
    });
    expect(screen.getByText("9 steps")).toBeDefined();
    await user.click(summaryBtn);
    expect(screen.getByText("Failed")).toBeDefined();
    expect(screen.getByText("tavily")).toBeDefined();
    await user.click(
        screen.getByRole("button", { name: /^custom_tool\s*arg/u }),
    );
    expect(onInspectStep).toHaveBeenCalledTimes(1);

    rerender(
        <TurnView
            turn={{
                id: "t2",
                userMessage: baseItem("u2", "user", {
                    content: "Aborted turn",
                    createdAtMs: new Date(2026, 9, 31, 14, 5).getTime(),
                }),
                finalReply: baseItem("a2", "assistant", { status: "aborted" }),
                steps: [
                    makeStep({
                        id: "s-think-run",
                        kind: "thinking",
                        argument: "Analyzing",
                        plainArgument: true,
                        state: "running",
                        detail: { kind: "prose", text: "Analyzing" },
                    }),
                    makeStep({
                        id: "s-nameless",
                        toolName: undefined,
                        argument: "",
                    }),
                ],
                open: false,
            }}
            activePaneStepId={undefined}
            onInspectStep={onInspectStep}
            onInspectCode={onInspectCode}
        />,
    );
    expect(screen.getByText("14:05")).toBeDefined();
    expect(screen.getByText("Generation stopped.")).toBeDefined();
    expect(screen.getByRole("button", { name: /Thinking…/u })).toBeDefined();

    rerender(
        <TurnView
            turn={{
                id: "t3",
                userMessage: baseItem("u3", "user", { content: "Fallback" }),
                finalReply: baseItem("a3", "assistant", {
                    content: "Streaming reply",
                    status: "streaming",
                }),
                steps: [
                    makeStep({
                        id: "s-only-nameless",
                        toolName: undefined,
                        argument: "",
                    }),
                ],
                open: true,
            }}
            activePaneStepId={undefined}
            onInspectStep={onInspectStep}
            onInspectCode={onInspectCode}
        />,
    );
    expect(screen.getByText(paragraphText("Streaming reply"))).toBeDefined();
    expect(screen.getAllByText("1 step").length).toBeGreaterThanOrEqual(1);

    rerender(
        <TurnView
            turn={{
                id: "t4",
                userMessage: baseItem("u4", "user", { content: "Steps only" }),
                finalReply: undefined,
                steps: [
                    makeStep({
                        id: "s-only",
                        toolName: "bash",
                        argument: "pwd",
                    }),
                ],
                open: false,
            }}
            activePaneStepId={undefined}
            onInspectStep={onInspectStep}
            onInspectCode={onInspectCode}
        />,
    );
    expect(screen.getByRole("button", { name: /ran pwd/u })).toBeDefined();

    rerender(
        <TurnView
            turn={{
                id: "t5",
                userMessage: baseItem("u5", "user", { content: "No reply" }),
                finalReply: undefined,
                steps: [],
                open: false,
            }}
            activePaneStepId={undefined}
            onInspectStep={onInspectStep}
            onInspectCode={onInspectCode}
        />,
    );
    expect(screen.getByText("No reply")).toBeDefined();

    rerender(
        <TurnView
            turn={{
                id: "t6",
                userMessage: baseItem("u6", "user", {
                    content: "Empty settled",
                }),
                finalReply: baseItem("a6", "assistant", { model: "" }),
                steps: [],
                open: false,
            }}
            activePaneStepId={undefined}
            onInspectStep={onInspectStep}
            onInspectCode={onInspectCode}
        />,
    );
    expect(screen.getByText("Empty settled")).toBeDefined();
});

it("shows a failure line with its detail under a failed reply and notes a filtered one", async () => {
    const user = userEvent.setup();
    const onInspectStep = vi.fn<(step: TurnStep) => void>();
    const onInspectCode = vi.fn<(code: string, language: string) => void>();
    const failure = create(FailureSchema, {
        kind: {
            case: "unavailable",
            value: { reason: Unavailable_Reason.REPLY_INTERRUPTED },
        },
        detail: "stream ended without a terminal event",
    });

    const { rerender } = render(
        <TurnView
            turn={{
                id: "t1",
                userMessage: baseItem("u1", "user", { content: "Ask" }),
                finalReply: baseItem("a1", "assistant", {
                    content: "Partial",
                    status: "error",
                    failure,
                }),
                steps: [],
                open: false,
            }}
            activePaneStepId={undefined}
            onInspectStep={onInspectStep}
            onInspectCode={onInspectCode}
        />,
    );

    expect(
        screen.getByText("The reply was interrupted, try again"),
    ).toBeDefined();
    expect(
        screen.queryByText("stream ended without a terminal event"),
    ).toBeNull();

    await user.click(screen.getByRole("button", { name: "Show details" }));

    expect(
        screen.getByText("stream ended without a terminal event"),
    ).toBeDefined();

    rerender(
        <TurnView
            turn={{
                id: "t2",
                userMessage: baseItem("u2", "user", { content: "Ask again" }),
                finalReply: baseItem("a2", "assistant", {
                    content: "Cut short",
                    contentFiltered: true,
                }),
                steps: [],
                open: false,
            }}
            activePaneStepId={undefined}
            onInspectStep={onInspectStep}
            onInspectCode={onInspectCode}
        />,
    );

    expect(
        screen.getByText("The provider's content policy stopped this reply"),
    ).toBeDefined();
    expect(screen.queryByText("The reply was interrupted, try again")).toBe(
        null,
    );
});
