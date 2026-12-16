import { describe, expect, it } from "vitest";

import {
    EMPTY_SESSION_SLICE,
    groupTurns,
    nonEmptyId,
    resolveActivePath,
    resolveSendParent,
    toLiveTurn,
} from "./active-path";
import type { UiMessage } from "./ui-message";

const msg = (
    id: string,
    role: UiMessage["role"],
    patch: Partial<UiMessage> = {},
): UiMessage => ({
    id,
    role,
    blocks: [],
    content: "",
    thinking: "",
    status: "done",
    providerId: role === "assistant" ? "p1" : "",
    model: role === "assistant" ? "m1" : "",
    toolCalls: [],
    ...patch,
});

describe("resolveActivePath, nonEmptyId, and resolveSendParent", () => {
    it("normalizes empty ids and resolves SendInputRequest branch targets", () => {
        expect(EMPTY_SESSION_SLICE.streaming).toBe(false);
        expect(EMPTY_SESSION_SLICE.settledTurns).toEqual([]);
        expect(EMPTY_SESSION_SLICE.liveTurn).toBeNull();
        expect(EMPTY_SESSION_SLICE.reconnecting).toBe(false);
        expect(EMPTY_SESSION_SLICE.queuedInputs).toEqual([]);
        expect(nonEmptyId(undefined)).toBeUndefined();
        expect(nonEmptyId("")).toBeUndefined();
        expect(nonEmptyId("id-1")).toBe("id-1");

        expect(resolveSendParent(undefined, null, "a1")).toEqual({
            branch: undefined,
            targetParentId: "a1",
        });
        expect(resolveSendParent("", null, "a1")).toEqual({
            branch: { case: "fromRoot", value: true },
            targetParentId: undefined,
        });
        expect(resolveSendParent("u1", null, "a1")).toEqual({
            branch: { case: "parentMessageId", value: "u1" },
            targetParentId: "u1",
        });
        expect(
            resolveSendParent(undefined, { parentId: undefined }, "a1"),
        ).toEqual({
            branch: { case: "fromRoot", value: true },
            targetParentId: undefined,
        });
        expect(resolveSendParent(undefined, { parentId: "a0" }, "a1")).toEqual({
            branch: { case: "parentMessageId", value: "a0" },
            targetParentId: "a0",
        });

        const items = [msg("u1", "user", { content: "hi" })];
        expect(resolveActivePath(items, undefined)).toEqual([]);
        expect(resolveActivePath(items, "missing")).toEqual([]);
    });

    it("walks from leaf to root and reverses to oldest-first, guarding cycles", () => {
        const items = [
            msg("u1", "user", { content: "q1" }),
            msg("a1", "assistant", { parentId: "u1", content: "ans1" }),
            msg("a1b", "assistant", { parentId: "u1", content: "alt" }),
            msg("u2", "user", { parentId: "a1", content: "q2" }),
        ];
        expect(resolveActivePath(items, "u2").map((m) => m.id)).toEqual([
            "u1",
            "a1",
            "u2",
        ]);

        const cyclic = [
            msg("c1", "user", { parentId: "c2" }),
            msg("c2", "assistant", { parentId: "c1" }),
        ];
        expect(resolveActivePath(cyclic, "c2").map((m) => m.id)).toEqual([
            "c1",
            "c2",
        ]);
    });
});

describe("groupTurns", () => {
    it("groups turns, builds steps from blocks, and skips orphan leading messages", () => {
        const path = [
            msg("orphan", "assistant", { content: "ignored" }),
            msg("u1", "user", { content: "first" }),
            msg("a1", "assistant", {
                parentId: "u1",
                blocks: [
                    {
                        kind: "tool_call",
                        id: "c1",
                        name: "bash",
                        arguments: '{"command":"ls"}',
                    },
                ],
                toolCalls: [
                    {
                        id: "c1",
                        name: "bash",
                        arguments: '{"command":"ls"}',
                        output: "ok",
                        details: "",
                        isError: false,
                        state: "done",
                    },
                ],
            }),
            msg("t1", "tool", { parentId: "a1" }),
            msg("u2", "user", { parentId: "t1", content: "second" }),
            msg("u3", "user", { parentId: "u2", content: "third" }),
            msg("a3", "assistant", {
                parentId: "u3",
                status: "streaming",
                blocks: [{ kind: "thinking", thinking: "pondering" }],
                thinking: "pondering",
            }),
        ];

        const turns = groupTurns(path);

        expect(turns).toHaveLength(3);
        expect(turns[0]).toMatchObject({ id: "u1" });
        expect(turns[0]?.finalReply?.id).toBe("a1");
        expect(turns[0]?.steps).toHaveLength(1);
        expect(turns[1]).toMatchObject({ id: "u2", finalReply: undefined });
        expect(turns[2]).toMatchObject({ id: "u3" });
        expect(turns[2]?.finalReply?.id).toBe("a3");
        expect(toLiveTurn([])).toBeNull();
        expect(toLiveTurn([msg("u0", "user")])?.id).toBe("u0");
    });
});
