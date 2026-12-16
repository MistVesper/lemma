import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { timestampFromMs } from "@bufbuild/protobuf/wkt";
import { describe, expect, it } from "vitest";

import {
    MessageRole,
    MessageSchema,
    MessageStatus,
} from "@/gen/lemma/v1/session_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";

import { NO_SEARCHES } from "./live-state";
import { buildTurnSteps, formatToolArgument } from "./step-details";

type BlockInit = NonNullable<
    MessageInitShape<typeof MessageSchema>["blocks"]
>[number];

const text = (value: string): BlockInit => ({
    kind: { case: "text", value: { text: value } },
});

const thinking = (
    value: string,
    startedMs: number,
    finishedMs?: number,
): BlockInit => ({
    kind: {
        case: "thinking",
        value: {
            thinking: value,
            startedAt: timestampFromMs(startedMs),
            ...(finishedMs === undefined
                ? {}
                : { finishedAt: timestampFromMs(finishedMs) }),
        },
    },
});

const toolCall = (id: string, name: string, args = "{}"): BlockInit => ({
    kind: { case: "toolCall", value: { id, name, arguments: args } },
});

const webSearch = (id: string, query: string): BlockInit => ({
    kind: {
        case: "webSearch",
        value: {
            id,
            query,
            sources: [{ title: "Lemma", url: "https://lemma.test" }],
        },
    },
});

const step = (
    id: string,
    blocks: BlockInit[],
    status = MessageStatus.DONE,
): Message =>
    create(MessageSchema, { id, role: MessageRole.ASSISTANT, status, blocks });

const result = (
    id: string,
    callId: string,
    output: string,
    init: { isError?: boolean; status?: MessageStatus } = {},
): Message =>
    create(MessageSchema, {
        id,
        role: MessageRole.TOOL,
        status: init.status ?? MessageStatus.DONE,
        blocks: output === "" ? [] : [text(output)],
        toolResult: { toolCallId: callId, isError: init.isError ?? false },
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
        ["read_file", "not-json", "not-json"],
        ["read_file", "[1,2]", "[1,2]"],
    ])("formats %s(%s) -> %s", (name, args, expected) => {
        expect(formatToolArgument(name, args)).toBe(expected);
    });
});

describe("buildTurnSteps", () => {
    it("keeps block order and pairs each tool call with the result before the next step", () => {
        const items = [
            step("a1", [
                thinking("  First thought\nmore", 1000, 1500),
                toolCall("c1", "bash", '{"command":"pwd"}'),
                text("prose stays out of the timeline"),
                toolCall("c2", "read_file", '{"path":"a.ts"}'),
            ]),
            result("r1", "c1", "/work"),
            step(
                "a2",
                [thinking("Second thought", 2000), webSearch("ws1", "lemma")],
                MessageStatus.UNSPECIFIED,
            ),
        ];

        const open = buildTurnSteps(items, true, new Set(["ws1"]));
        const closed = buildTurnSteps(items, false, NO_SEARCHES);

        expect(open.map((s) => [s.id, s.kind, s.state, s.argument])).toEqual([
            ["a1:thinking:0", "thinking", "done", "First thought"],
            ["c1", "tool", "done", "pwd"],
            ["c2", "tool", "running", "a.ts"],
            ["a2:thinking:0", "thinking", "running", "Second thought"],
            ["ws1", "tool", "running", "lemma"],
        ]);
        expect(open[0]).toMatchObject({ startedAt: 1000, finishedAt: 1500 });
        expect(open[1]?.detail).toEqual({ kind: "output", text: "/work" });
        expect(open[4]).toMatchObject({
            toolName: "web_search",
            plainArgument: true,
            detail: {
                kind: "web",
                hits: [{ title: "Lemma", url: "https://lemma.test" }],
            },
        });
        expect(closed.map((s) => s.state)).toEqual([
            "done",
            "done",
            "done",
            "running",
            "done",
        ]);
    });

    it("pairs a call ID that two steps reuse with each step's own result", () => {
        const steps = buildTurnSteps(
            [
                step("a1", [toolCall("call_0", "bash")]),
                result("r1", "call_0", "first"),
                step("a2", [toolCall("call_0", "bash")]),
                result("r2", "call_0", "second"),
                step("a3", [text("done")]),
            ],
            false,
            NO_SEARCHES,
        );

        expect(steps.map((s) => s.detail)).toEqual([
            { kind: "output", text: "first" },
            { kind: "output", text: "second" },
        ]);
    });

    it("shows a running result's raw output and parses a settled result once", () => {
        const call = toolCall("c1", "read_file", '{"path":"src/main.ts"}');
        const running = result("tool-call:c1", "c1", '"partial', {
            status: MessageStatus.UNSPECIFIED,
        });
        const settled = result("r1", "c1", JSON.stringify("const x = 1;"));
        const items = [step("a1", [call]), settled];

        const [live] = buildTurnSteps(
            [step("a1", [call]), running],
            true,
            NO_SEARCHES,
        );
        const [first] = buildTurnSteps(items, false, NO_SEARCHES);
        const [second] = buildTurnSteps(items, false, NO_SEARCHES);

        expect(live).toMatchObject({
            state: "running",
            argument: "src/main.ts",
            detail: { kind: "output", text: '"partial' },
        });
        expect(first?.detail).toEqual({
            kind: "code",
            code: "const x = 1;",
            language: "ts",
        });
        expect(second?.detail).toBe(first?.detail);
    });

    it("marks a failed call self-healed by a later success or a later finished step", () => {
        const sameStepFixed = buildTurnSteps(
            [
                step("a1", [
                    toolCall("c1", "read_file"),
                    toolCall("c2", "read_file"),
                    toolCall("c3", "read_file"),
                ]),
                result("r1", "c1", "not found", { isError: true }),
                result("r2", "c2", "denied", { isError: true }),
                result("r3", "c3", "ok"),
            ],
            false,
            NO_SEARCHES,
        );
        const laterStepDone = buildTurnSteps(
            [
                step("a1", [toolCall("c1", "bash")]),
                result("r1", "c1", "failed", { isError: true }),
                step("a2", [text("Recovered anyway.")]),
            ],
            false,
            NO_SEARCHES,
        );
        const unrecovered = buildTurnSteps(
            [
                step("a1", [toolCall("c1", "bash")], MessageStatus.ERROR),
                result("r1", "c1", "boom", { isError: true }),
            ],
            false,
            NO_SEARCHES,
        );

        expect(sameStepFixed.map((s) => [s.isError, s.selfHealed])).toEqual([
            [true, true],
            [true, true],
            [false, false],
        ]);
        expect(sameStepFixed[0]?.detail).toEqual({
            kind: "output",
            text: "not found",
        });
        expect(laterStepDone[0]).toMatchObject({
            isError: true,
            selfHealed: true,
        });
        expect(unrecovered[0]).toMatchObject({
            isError: true,
            selfHealed: false,
        });
    });

    it("leaves a blank first thinking line as an empty argument", () => {
        expect(
            buildTurnSteps(
                [step("a1", [thinking("   \n  ", 1000, 2000)])],
                false,
                NO_SEARCHES,
            )[0],
        ).toMatchObject({ id: "a1:thinking:0", argument: "", state: "done" });
    });
});
