import { describe, expect, it } from "vitest";

import type { ClientFailure } from "@/rpc/errors";
import { wireMessage } from "@/testing/wire";

import type { ClientMessage } from "./client-message";
import { closeTurn, openLive } from "./live-state";
import type { WatchState } from "./live-state";

const AT = 5000;

const message = (
    init: Partial<ClientMessage> & Pick<ClientMessage, "id" | "role">,
): ClientMessage => ({
    ...wireMessage({ id: init.id, role: init.role }),
    status: "unspecified",
    ...init,
});

const providerFailure = (detail: string): ClientFailure => ({
    reason: "provider_failure",
    detail,
});

const u1 = message({ id: "u1", role: "user", status: "done" });

const watching = (
    messages: readonly ClientMessage[],
    leafId: string | undefined,
    unsettled: readonly ClientMessage[] = [],
): WatchState => ({ messages, leafId, live: openLive(unsettled) });

describe("closeTurn", () => {
    it("settles a streaming step with the outcome and ends its open thinking", () => {
        const streaming = message({
            id: "a1",
            parentId: "u1",
            role: "assistant",
            blocks: [
                {
                    case: "thinking",
                    value: { thinking: "hm", startedAt: 1000 },
                },
            ],
        });

        const closed = closeTurn(
            watching([u1], "a1", [streaming]),
            "aborted",
            undefined,
            AT,
        );

        expect(closed.messages.map((m) => [m.id, m.status])).toEqual([
            ["u1", "done"],
            ["a1", "aborted"],
        ]);
        expect(closed.messages[1]?.blocks).toMatchObject([
            { case: "thinking", value: { finishedAt: AT } },
        ]);
        expect(closed.leafId).toBe("a1");
        expect(closed.live).toMatchObject({ unsettled: [], turnOpen: false });
    });

    it("writes a failure onto the settled leaf step and keeps a matching outcome as is", () => {
        const done = message({
            id: "a1",
            parentId: "u1",
            role: "assistant",
            status: "done",
        });
        const aborted = message({
            id: "a1",
            parentId: "u1",
            role: "assistant",
            status: "aborted",
        });
        const messages = [u1, aborted];
        const failure = providerFailure("boom");

        const failed = closeTurn(
            watching([u1, done], "a1"),
            "error",
            failure,
            AT,
        );
        const unchanged = closeTurn(
            watching(messages, "a1"),
            "aborted",
            undefined,
            AT,
        );

        expect(failed.messages[1]).toMatchObject({ status: "error" });
        expect(failed.messages[1]?.failure).toBe(failure);
        expect(failed.messages[0]).toBe(u1);
        expect(unchanged.messages).toBe(messages);
    });

    it("adds an outcome message after a leaf user message or tool result", () => {
        const local = message({ id: "local", role: "user" });
        const running = message({
            id: "tool-call:c1",
            parentId: "a1",
            role: "tool",
            toolResult: { toolCallId: "c1", toolName: "bash", isError: false },
        });
        const failure = providerFailure("offline");

        const unsent = closeTurn(
            watching([], "local", [local]),
            "error",
            failure,
            AT,
        );
        const cancelled = closeTurn(
            watching([u1], "tool-call:c1", [running]),
            "aborted",
            undefined,
            AT,
        );

        expect(unsent.messages.map((m) => [m.id, m.status, m.failure])).toEqual(
            [
                ["local", "done", undefined],
                ["local:outcome", "error", failure],
            ],
        );
        expect(unsent.messages[1]).toMatchObject({
            parentId: "local",
            role: "assistant",
        });
        expect(unsent.leafId).toBe("local:outcome");
        expect(cancelled.messages.map((m) => [m.id, m.status])).toEqual([
            ["u1", "done"],
            ["tool-call:c1", "aborted"],
            ["tool-call:c1:outcome", "aborted"],
        ]);
    });

    it("closes a done turn as is, a turn without a known leaf, and nothing twice", () => {
        const state = watching([u1], "u1");
        const done = closeTurn(state, "done", undefined, AT);
        const leafless = closeTurn(
            watching([], undefined),
            "aborted",
            undefined,
            AT,
        );

        expect(done.messages).toBe(state.messages);
        expect(done.live.turnOpen).toBe(false);
        expect(leafless.messages).toEqual([]);
        expect(closeTurn(done, "error", providerFailure("late"), AT)).toBe(
            done,
        );
    });
});
