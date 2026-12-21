import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { timestampFromMs } from "@bufbuild/protobuf/wkt";
import { describe, expect, it } from "vitest";

import { FailureSchema, Unavailable_Reason } from "@/gen/lemma/v1/errors_pb";
import {
    MessageRole,
    MessageSchema,
    MessageStatus,
} from "@/gen/lemma/v1/session_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";

import { closeTurn, openLive } from "./live-state";
import type { WatchState } from "./live-state";

const AT = timestampFromMs(5000);

const message = (init: MessageInitShape<typeof MessageSchema>): Message =>
    create(MessageSchema, init);

const unavailable = (reason: Unavailable_Reason, detail: string) =>
    create(FailureSchema, {
        kind: { case: "unavailable", value: { reason } },
        detail,
    });

const u1 = message({
    id: "u1",
    role: MessageRole.USER,
    status: MessageStatus.DONE,
});

const watching = (
    messages: readonly Message[],
    leafId: string | undefined,
    unsettled: readonly Message[] = [],
): WatchState => ({ messages, leafId, live: openLive(unsettled) });

describe("closeTurn", () => {
    it("settles a streaming step with the outcome and ends its open thinking", () => {
        const streaming = message({
            id: "a1",
            parentId: "u1",
            role: MessageRole.ASSISTANT,
            blocks: [
                {
                    kind: {
                        case: "thinking",
                        value: {
                            thinking: "hm",
                            startedAt: timestampFromMs(1000),
                        },
                    },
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
            ["u1", MessageStatus.DONE],
            ["a1", MessageStatus.ABORTED],
        ]);
        expect(closed.messages[1]?.blocks).toMatchObject([
            { kind: { case: "thinking", value: { finishedAt: AT } } },
        ]);
        expect(closed.leafId).toBe("a1");
        expect(closed.live).toMatchObject({ unsettled: [], turnOpen: false });
    });

    it("writes a failure onto the settled leaf step and keeps a matching outcome as is", () => {
        const done = message({
            id: "a1",
            parentId: "u1",
            role: MessageRole.ASSISTANT,
            status: MessageStatus.DONE,
        });
        const aborted = message({
            id: "a1",
            parentId: "u1",
            role: MessageRole.ASSISTANT,
            status: MessageStatus.ABORTED,
        });
        const messages = [u1, aborted];
        const failure = unavailable(
            Unavailable_Reason.PROVIDER_FAILURE,
            "boom",
        );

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

        expect(failed.messages[1]).toMatchObject({
            status: MessageStatus.ERROR,
        });
        expect(failed.messages[1]?.failure).toBe(failure);
        expect(failed.messages[0]).toBe(u1);
        expect(unchanged.messages).toBe(messages);
    });

    it("adds an outcome message after a leaf user message or tool result", () => {
        const local = message({ id: "local", role: MessageRole.USER });
        const running = message({
            id: "tool-call:c1",
            parentId: "a1",
            role: MessageRole.TOOL,
            toolResult: { toolCallId: "c1" },
        });
        const failure = unavailable(
            Unavailable_Reason.ENGINE_DISCONNECTED,
            "offline",
        );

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
                ["local", MessageStatus.DONE, undefined],
                ["local:outcome", MessageStatus.ERROR, failure],
            ],
        );
        expect(unsent.messages[1]).toMatchObject({
            parentId: "local",
            role: MessageRole.ASSISTANT,
        });
        expect(unsent.leafId).toBe("local:outcome");
        expect(cancelled.messages.map((m) => [m.id, m.status])).toEqual([
            ["u1", MessageStatus.DONE],
            ["tool-call:c1", MessageStatus.ABORTED],
            ["tool-call:c1:outcome", MessageStatus.ABORTED],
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
        expect(
            closeTurn(
                done,
                "error",
                unavailable(Unavailable_Reason.PROVIDER_FAILURE, "late"),
                AT,
            ),
        ).toBe(done);
    });
});
