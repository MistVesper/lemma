import { describe, expect, it } from "vitest";

import type { UiContentBlock } from "./content-blocks";
import { buildTurnSteps, formatToolArgument } from "./step-details";
import type { UiMessage, UiToolCall } from "./ui-message";

const assistant = (id: string, patch: Partial<UiMessage> = {}): UiMessage => {
    const toolCalls = patch.toolCalls ?? [];
    const hasThinking =
        (patch.thinking !== undefined && patch.thinking !== "") ||
        patch.thinkingStartedAt !== undefined;
    const defaultBlocks: UiContentBlock[] = [
        ...(hasThinking
            ? [
                  {
                      kind: "thinking" as const,
                      thinking: patch.thinking ?? "",
                      startedAt: patch.thinkingStartedAt,
                      finishedAt: patch.thinkingFinishedAt,
                  },
              ]
            : []),
        ...toolCalls.map((tc) => ({
            kind: "tool_call" as const,
            id: tc.id,
            name: tc.name,
            arguments: tc.arguments,
        })),
        ...(patch.content !== undefined && patch.content !== ""
            ? [{ kind: "text" as const, text: patch.content }]
            : []),
    ];
    return {
        id,
        role: "assistant",
        blocks: patch.blocks ?? defaultBlocks,
        content: "",
        thinking: "",
        status: "done",
        providerId: "p1",
        model: "m1",
        toolCalls,
        ...patch,
    };
};

const toolCall = (
    id: string,
    name: string,
    patch: Partial<UiToolCall> = {},
): UiToolCall => ({
    id,
    name,
    arguments: "{}",
    output: "",
    details: "",
    isError: false,
    state: "done",
    ...patch,
});

describe("formatToolArgument", () => {
    it.each([
        ["read_file", '{"path":"src/app.ts"}', "src/app.ts"],
        ["write_file", '{"path":"notes.txt","content":"hi"}', "notes.txt"],
        ["bash", '{"command":"git status"}', "git status"],
        ["web_search", '{"query":"lemma architecture"}', "lemma architecture"],
        ["web_fetch", '{"url":"https://example.com"}', "https://example.com"],
        ["custom_tool", '{"x":1}', '{"x":1}'],
        ["read_file", '{"path":""}', '{"path":""}'],
        ["bash", '{"command":42}', '{"command":42}'],
        ["web_search", '{"query":null}', '{"query":null}'],
        ["web_fetch", '{"url":true}', '{"url":true}'],
        ["read_file", "not-json", "not-json"],
        ["read_file", "[1,2]", "[1,2]"],
    ])("formats %s(%s) -> %s", (name, args, expected) => {
        expect(formatToolArgument(name, args)).toBe(expected);
    });
});

describe("buildTurnSteps", () => {
    it("preserves exact interleaved thinking and tool_call block order", () => {
        const interleaved = assistant("a-interleaved", {
            status: "streaming",
            blocks: [
                {
                    kind: "thinking",
                    thinking: "  First thought\nmore",
                    startedAt: 1000,
                    finishedAt: 1500,
                },
                {
                    kind: "tool_call",
                    id: "c1",
                    name: "bash",
                    arguments: '{"command":"pwd"}',
                },
                {
                    kind: "thinking",
                    thinking: "Second thought",
                    startedAt: 2000,
                },
                {
                    kind: "tool_call",
                    id: "c-unhydrated",
                    name: "read_file",
                    arguments: '{"path":"a.ts"}',
                },
                { kind: "text", text: "Final prose ignored in timeline" },
            ],
            toolCalls: [
                toolCall("c1", "bash", {
                    arguments: '{"command":"pwd"}',
                    output: "/work",
                }),
            ],
        });

        const steps = buildTurnSteps([interleaved]);
        expect(steps.map((s) => [s.id, s.kind, s.state, s.argument])).toEqual([
            ["a-interleaved:thinking:0", "thinking", "done", "First thought"],
            ["c1", "tool", "done", "pwd"],
            [
                "a-interleaved:thinking:2",
                "thinking",
                "running",
                "Second thought",
            ],
            ["c-unhydrated", "tool", "done", "a.ts"],
        ]);

        const emptyTimed = assistant("a-2", {
            status: "done",
            thinking: "   \n  ",
            thinkingStartedAt: 1000,
            thinkingFinishedAt: 2000,
        });
        expect(buildTurnSteps([emptyTimed])[0]).toMatchObject({
            id: "a-2:thinking:0",
            argument: "",
            state: "done",
        });
    });

    it("formats read_file, write_file, bash, and unknown tool payloads", () => {
        const step = assistant("a-1", {
            toolCalls: [
                toolCall("c1", "read_file", {
                    arguments: '{"path":"src/main.ts"}',
                    output: JSON.stringify("const x = 1;\nconst y = 2;"),
                }),
                toolCall("c2", "read_file", {
                    arguments: '{"path":"Makefile"}',
                    output: "all:",
                }),
                toolCall("c2b", "read_file", {
                    arguments: '{"path":"count.txt"}',
                    output: "123",
                }),
                toolCall("c3", "write_file", {
                    arguments: '{"path":"README.md","content":"# Hello"}',
                    output: '{"success":true}',
                }),
                toolCall("c4", "write_file", {
                    arguments: '{"path":"a.txt"}',
                    output: '{"success":true}',
                }),
                toolCall("c5", "write_file", {
                    arguments: "bad-json",
                    output: "ok",
                }),
                toolCall("c6", "bash", {
                    arguments: '{"command":"ls"}',
                    details: JSON.stringify({
                        exit_code: 0,
                        stdout: "file.txt",
                        stderr: "warn",
                        stopped: "timeout",
                    }),
                }),
                toolCall("c7", "bash", {
                    arguments: '{"command":"false"}',
                    details: JSON.stringify({ exit_code: 2 }),
                }),
                toolCall("c8", "bash", {
                    arguments: '{"command":"true"}',
                    details: JSON.stringify({ exit_code: 0 }),
                }),
                toolCall("c9", "bash", {
                    arguments: '{"command":"echo hi"}',
                    output: "plain text",
                    details: "not-json",
                }),
                toolCall("c10", "custom", {
                    arguments: "{}",
                    output: "custom output",
                }),
                toolCall("c11", "read_file", {
                    arguments: '{"path":"a.ts"}',
                    output: "",
                    state: "running",
                }),
            ],
        });

        const steps = buildTurnSteps([step]);

        expect(steps[0]).toMatchObject({
            detail: {
                kind: "code",
                code: "const x = 1;\nconst y = 2;",
                language: "ts",
            },
        });
        expect(steps[1]).toMatchObject({
            detail: { kind: "code", code: "all:", language: undefined },
        });
        expect(steps[2]).toMatchObject({
            detail: { kind: "code", code: "123", language: undefined },
        });
        expect(steps[3]).toMatchObject({
            detail: { kind: "code", code: "# Hello", language: "markdown" },
        });
        expect(steps[4]).toMatchObject({
            detail: { kind: "output", text: '{"success":true}' },
        });
        expect(steps[5]).toMatchObject({
            detail: { kind: "output", text: "ok" },
        });
        expect(steps[6]).toMatchObject({
            detail: { kind: "output", text: "file.txt\nwarn\n[timeout]" },
        });
        expect(steps[7]).toMatchObject({
            detail: { kind: "output", text: "exit 2" },
        });
        expect(steps[8]).toMatchObject({
            detail: { kind: "output", text: "" },
        });
        expect(steps[9]).toMatchObject({
            detail: { kind: "output", text: "plain text" },
        });
        expect(steps[10]).toMatchObject({
            detail: { kind: "output", text: "custom output" },
        });
        expect(steps[11]).toMatchObject({
            state: "running",
            detail: { kind: "output", text: "" },
        });
    });

    it("parses web_search and web_fetch details/outputs with via and fallback", () => {
        const step = assistant("a-1", {
            toolCalls: [
                toolCall("s1", "web_search", {
                    arguments: '{"query":"rust"}',
                    details: JSON.stringify({
                        provider: "exa",
                        note: "Top hits",
                        results: [
                            "skip-non-object",
                            null,
                            {
                                title: "Rust",
                                url: "https://rust-lang.org",
                                snippet: "Systems language",
                            },
                            {
                                url: "https://doc.rust-lang.org",
                                summary: "Docs summary",
                            },
                            { text: "Fallback text" },
                            {},
                        ],
                    }),
                }),
                toolCall("s2", "web_search", {
                    arguments: '{"query":"bad"}',
                    output: "plain fallback",
                }),
                toolCall("f1", "web_fetch", {
                    arguments: '{"url":"https://a.com"}',
                    details: JSON.stringify({
                        provider: "deepseek",
                        title: "Title",
                        content: "Body",
                    }),
                }),
                toolCall("f2", "web_fetch", {
                    arguments: '{"url":"https://b.com"}',
                    output: JSON.stringify({ text: "Only text" }),
                }),
                toolCall("f3", "web_fetch", {
                    arguments: '{"url":"https://c.com"}',
                    output: JSON.stringify({ title: "Only title" }),
                }),
                toolCall("f4", "web_fetch", {
                    arguments: '{"url":"https://d.com"}',
                    output: JSON.stringify({}),
                }),
                toolCall("f5", "web_fetch", {
                    arguments: '{"url":"https://e.com"}',
                    output: "raw fetch",
                }),
            ],
        });

        const steps = buildTurnSteps([step]);

        expect(steps[0]).toMatchObject({
            plainArgument: true,
            via: "exa",
            detail: {
                kind: "web",
                note: "Top hits",
                hits: [
                    {
                        title: "Rust",
                        url: "https://rust-lang.org",
                        snippet: "Systems language",
                    },
                    {
                        title: "https://doc.rust-lang.org",
                        url: "https://doc.rust-lang.org",
                        snippet: "Docs summary",
                    },
                    { title: "", url: "", snippet: "Fallback text" },
                    { title: "", url: "", snippet: "" },
                ],
            },
        });
        expect(steps[1]).toMatchObject({
            via: undefined,
            detail: { kind: "output", text: "plain fallback" },
        });
        expect(steps[2]).toMatchObject({
            via: "deepseek",
            detail: { kind: "output", text: "Title\n\nBody" },
        });
        expect(steps[3]).toMatchObject({
            detail: { kind: "output", text: "Only text" },
        });
        expect(steps[4]).toMatchObject({
            detail: { kind: "output", text: "Only title" },
        });
        expect(steps[5]).toMatchObject({
            detail: { kind: "output", text: "{}" },
        });
        expect(steps[6]).toMatchObject({
            detail: { kind: "output", text: "raw fetch" },
        });
    });

    it("detects self-healed tool errors vs unrecovered failures", () => {
        const sameTurnFixed = buildTurnSteps([
            assistant("a-1", {
                toolCalls: [
                    toolCall("c1", "read_file", {
                        arguments: '{"path":"missing.txt"}',
                        output: "not found",
                        isError: true,
                    }),
                    toolCall("c2", "read_file", {
                        arguments: '{"path":"found.txt"}',
                        output: "ok",
                        isError: false,
                    }),
                ],
            }),
        ]);
        expect(sameTurnFixed[0]).toMatchObject({
            isError: true,
            selfHealed: true,
            detail: { kind: "output", text: "not found" },
        });
        expect(sameTurnFixed[1]).toMatchObject({
            isError: false,
            selfHealed: false,
        });

        const nextStepDone = buildTurnSteps([
            assistant("a-1", {
                toolCalls: [
                    toolCall("c1", "bash", {
                        arguments: '{"command":"bad"}',
                        output: "failed",
                        isError: true,
                    }),
                ],
            }),
            assistant("a-2", { status: "done", content: "Recovered anyway." }),
        ]);
        expect(nextStepDone[0]).toMatchObject({
            isError: true,
            selfHealed: true,
        });

        const unrecovered = buildTurnSteps([
            assistant("a-1", {
                toolCalls: [
                    toolCall("c1", "bash", {
                        arguments: '{"command":"bad"}',
                        output: "boom",
                        isError: true,
                    }),
                ],
            }),
        ]);
        expect(unrecovered[0]).toMatchObject({
            isError: true,
            selfHealed: false,
        });
    });

    it("shows built-in web searches as search steps with their cited sources", () => {
        const search: UiContentBlock = {
            kind: "web_search",
            id: "ws1",
            query: "lemma agents",
            sources: [
                { title: "Lemma", url: "https://lemma.test", snippet: "" },
            ],
            state: "running",
            startedAt: 1000,
        };

        const [running] = buildTurnSteps([
            assistant("a-live", { status: "streaming", blocks: [search] }),
        ]);
        const [settled] = buildTurnSteps([
            assistant("a-done", { blocks: [search] }),
        ]);

        expect(running).toEqual({
            id: "ws1",
            kind: "tool",
            toolName: "web_search",
            argument: "lemma agents",
            plainArgument: true,
            startedAt: 1000,
            finishedAt: undefined,
            isError: false,
            selfHealed: false,
            state: "running",
            detail: {
                kind: "web",
                hits: [
                    { title: "Lemma", url: "https://lemma.test", snippet: "" },
                ],
            },
        });
        expect(settled?.state).toBe("done");
    });
});
