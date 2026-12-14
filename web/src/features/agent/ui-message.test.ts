import { create } from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";
import { expect, it } from "vitest";

import {
    MessageRole,
    MessageSchema,
    MessageStatus,
} from "@/gen/lemma/v1/session_pb";

import {
    hydrateToolResults,
    isBlankReply,
    settleStreamingMessage,
    toUiMessage,
} from "./ui-message";

const startedMs = Date.parse("2026-10-29T10:00:00.000Z");
const finishedMs = Date.parse("2026-10-29T10:00:02.500Z");
const startedAt = timestampFromDate(new Date(startedMs));
const finishedAt = timestampFromDate(new Date(finishedMs));

it("maps ordered blocks, thinking bounds, and hydrated tool-result metadata", () => {
    const assistant = toUiMessage(
        create(MessageSchema, {
            id: "assistant-1",
            role: MessageRole.ASSISTANT,
            blocks: [
                {
                    kind: {
                        case: "thinking",
                        value: {
                            thinking: "considering",
                            startedAt,
                            finishedAt,
                        },
                    },
                },
                {
                    kind: {
                        case: "toolCall",
                        value: {
                            id: "call-1",
                            name: "bash",
                            arguments: '{"command":"ls"}',
                        },
                    },
                },
                {
                    kind: {
                        case: "thinking",
                        value: {
                            thinking: "checking result",
                            startedAt,
                            finishedAt,
                        },
                    },
                },
                { kind: { case: "text", value: { text: "First line" } } },
                { kind: { case: "text", value: { text: "Second line" } } },
                {},
            ],
        }),
    );
    const toolResultMsg = toUiMessage(
        create(MessageSchema, {
            id: "tool-1",
            role: MessageRole.TOOL,
            blocks: [{ kind: { case: "text", value: { text: "a.txt" } } }],
            toolResult: {
                toolCallId: "call-1",
                toolName: "bash",
                isError: false,
                details: '{"exit_code":0,"stdout":"a.txt"}',
                startedAt,
                finishedAt,
            },
        }),
    );

    expect(assistant.blocks).toHaveLength(5);
    expect(assistant.content).toBe("First line\n\nSecond line");
    expect(assistant.thinking).toBe("considering\n\nchecking result");
    expect(assistant.thinkingStartedAt).toBe(startedMs);
    expect(assistant.thinkingFinishedAt).toBe(finishedMs);

    const [hydrated] = hydrateToolResults([assistant, toolResultMsg]);
    expect(hydrated?.toolCalls[0]).toMatchObject({
        id: "call-1",
        output: "a.txt",
        details: '{"exit_code":0,"stdout":"a.txt"}',
        isError: false,
        startedAt: startedMs,
        finishedAt: finishedMs,
        state: "done",
    });
});

it("keeps timestamps absent when omitted and ignores empty toolCallId", () => {
    const assistant = toUiMessage(
        create(MessageSchema, {
            id: "assistant-1",
            role: MessageRole.ASSISTANT,
            blocks: [
                {
                    kind: {
                        case: "toolCall",
                        value: {
                            id: "call-1",
                            name: "read_file",
                            arguments: "{}",
                        },
                    },
                },
            ],
        }),
    );
    const untimedResult = toUiMessage(
        create(MessageSchema, {
            id: "tool-1",
            role: MessageRole.TOOL,
            blocks: [{ kind: { case: "text", value: { text: "contents" } } }],
            toolResult: { toolCallId: "call-1" },
        }),
    );
    const emptyToolId = toUiMessage(
        create(MessageSchema, {
            id: "tool-2",
            role: MessageRole.TOOL,
            toolResult: { toolCallId: "" },
        }),
    );
    const orphanTool = toUiMessage(
        create(MessageSchema, {
            id: "tool-3",
            role: MessageRole.TOOL,
            blocks: [{ kind: { case: "text", value: { text: "ignored" } } }],
        }),
    );

    expect(emptyToolId.toolResult).toBeUndefined();
    expect(orphanTool.toolResult).toBeUndefined();
    const [unmatched] = hydrateToolResults([assistant, orphanTool]);
    expect(unmatched?.toolCalls[0]?.output).toBe("");

    const [hydrated] = hydrateToolResults([assistant, untimedResult]);
    expect(hydrated?.toolCalls[0]).toMatchObject({
        output: "contents",
        details: "",
        startedAt: undefined,
        finishedAt: undefined,
    });
});

it.each([
    [MessageStatus.UNSPECIFIED, "", "done", undefined],
    [MessageStatus.ABORTED, "", "aborted", undefined],
    [MessageStatus.ERROR, "rate limited", "error", "rate limited"],
    [MessageStatus.DONE, "", "done", undefined],
] as const)(
    "maps stored status %s with error %j",
    (status, error, expectedStatus, expectedError) => {
        const item = toUiMessage(
            create(MessageSchema, { id: "assistant-1", status, error }),
        );

        expect(item.status).toBe(expectedStatus);
        expect(item.error).toBe(expectedError);
    },
);

it("maps parentId, label, createdAtMs, isBlankReply, and settleStreamingMessage", () => {
    const user = toUiMessage(
        create(MessageSchema, {
            id: "user-1",
            parentId: "root-0",
            role: MessageRole.USER,
            blocks: [{ kind: { case: "text", value: { text: "hello" } } }],
            createdAt: startedAt,
            label: "checkpoint",
        }),
    );
    const cleared = toUiMessage(
        create(MessageSchema, {
            id: "user-2",
            parentId: "",
            role: MessageRole.USER,
            label: "",
        }),
    );

    expect(user).toMatchObject({
        id: "user-1",
        parentId: "root-0",
        role: "user",
        content: "hello",
        createdAtMs: startedMs,
        label: "checkpoint",
    });
    expect(cleared.parentId).toBeUndefined();
    expect(cleared.label).toBeUndefined();
    expect(cleared.createdAtMs).toBeUndefined();

    const blank = toUiMessage(
        create(MessageSchema, { id: "a-1", role: MessageRole.ASSISTANT }),
    );
    expect(isBlankReply(blank)).toBe(true);
    expect(isBlankReply({ ...blank, content: "hi" })).toBe(false);
    expect(
        isBlankReply({
            ...blank,
            blocks: [{ kind: "thinking", thinking: "" }],
        }),
    ).toBe(false);

    const settled = settleStreamingMessage(
        {
            ...blank,
            status: "streaming",
            toolCalls: [
                {
                    id: "c1",
                    name: "bash",
                    arguments: "{}",
                    output: "",
                    details: "",
                    isError: false,
                    state: "running",
                },
                {
                    id: "c2",
                    name: "read_file",
                    arguments: "{}",
                    output: "",
                    details: "",
                    isError: false,
                    state: "done",
                    finishedAt: 50,
                },
            ],
        },
        "aborted",
        99,
    );
    expect(settled.toolCalls[0]).toMatchObject({
        state: "done",
        finishedAt: 99,
    });
    expect(settled.toolCalls[1]).toMatchObject({
        state: "done",
        finishedAt: 50,
    });
});

it("maps a stored built-in web search with its cited sources", () => {
    const reply = toUiMessage(
        create(MessageSchema, {
            id: "a-search",
            role: MessageRole.ASSISTANT,
            blocks: [
                {
                    kind: {
                        case: "webSearch",
                        value: {
                            id: "ws1",
                            query: "lemma agents",
                            sources: [
                                {
                                    title: "Lemma",
                                    url: "https://lemma.test",
                                    snippet: "Agents everywhere",
                                },
                            ],
                        },
                    },
                },
                { kind: { case: "text", value: { text: "Found it." } } },
            ],
        }),
    );

    expect(reply.blocks).toEqual([
        {
            kind: "web_search",
            id: "ws1",
            query: "lemma agents",
            sources: [
                {
                    title: "Lemma",
                    url: "https://lemma.test",
                    snippet: "Agents everywhere",
                },
            ],
            state: "done",
        },
        { kind: "text", text: "Found it." },
    ]);
    expect(reply.content).toBe("Found it.");
});
