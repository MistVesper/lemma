import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { describe, expect, it } from "vitest";

import {
    MessageRole,
    MessageSchema,
    MessageStatus,
} from "@/gen/lemma/v1/session_pb";
import type { Message } from "@/gen/lemma/v1/session_pb";

import {
    replyState,
    resolveActivePath,
    selectConversation,
    settledLeafId,
} from "./conversation";
import type { ConversationTurn } from "./conversation";
import { openLive } from "./live-state";
import type { LiveState } from "./live-state";

const message = (
    id: string,
    role: MessageRole,
    parentId: string | undefined,
    init: MessageInitShape<typeof MessageSchema> = {},
): Message =>
    create(MessageSchema, {
        id,
        role,
        status: MessageStatus.DONE,
        ...(parentId === undefined ? {} : { parentId }),
        ...init,
    });

const user = (id: string, parentId?: string) =>
    message(id, MessageRole.USER, parentId);
const assistant = (
    id: string,
    parentId: string,
    init: MessageInitShape<typeof MessageSchema> = {},
) => message(id, MessageRole.ASSISTANT, parentId, init);

const orphan = assistant("orphan", "missing");
const u1 = user("u1", "orphan");
const a1 = assistant("a1", "u1");
const u2 = user("u2", "a1");
const a2 = assistant("a2", "u2");
const u3 = user("u3", "a2");
const messages = [orphan, u1, a1, u2, a2, u3];

const live = (
    unsettled: readonly Message[],
    patch: Partial<LiveState> = {},
): LiveState => ({ ...openLive(unsettled), ...patch });

describe("selectConversation", () => {
    it("splits the active path at the open turn and skips messages before the first question", () => {
        const streaming = message("a3", MessageRole.ASSISTANT, "u3", {
            status: MessageStatus.UNSPECIFIED,
            blocks: [{ kind: { case: "text", value: { text: "partial" } } }],
        });
        const conversation = selectConversation({
            messages: [...messages, assistant("a2b", "u2")],
            leafId: "a3",
            live: live([streaming]),
        });
        const closedRun = selectConversation({
            messages,
            leafId: "u3",
            live: live([], { turnOpen: false }),
        });

        expect(conversation.settledTurns.map((turn) => turn.id)).toEqual([
            "u1",
            "u2",
        ]);
        expect(conversation.settledTurns[1]?.finalReply).toBe(a2);
        expect(conversation.liveTurn).toMatchObject({
            id: "u3",
            userMessage: u3,
            finalReply: streaming,
            open: true,
        });
        expect(closedRun.settledTurns.map((turn) => turn.id)).toEqual([
            "u1",
            "u2",
            "u3",
        ]);
        expect(closedRun.liveTurn).toBeNull();
    });

    it("keeps closed turns and their list across streamed frames and rebuilds a changed turn", () => {
        const source = { messages, leafId: "u3", live: live([]) };
        const first = selectConversation(source);
        const remembered = selectConversation(source);
        const frame = selectConversation({ ...source, live: live([]) });
        const labeled = messages.with(4, { ...a2, label: "kept" });
        const relabeled = selectConversation({ ...source, messages: labeled });

        expect(remembered).toBe(first);
        expect(frame).not.toBe(first);
        expect(frame.settledTurns).toBe(first.settledTurns);
        expect(frame.liveTurn).not.toBe(first.liveTurn);
        expect(relabeled.settledTurns[0]).toBe(first.settledTurns[0]);
        expect(relabeled.settledTurns[1]).not.toBe(first.settledTurns[1]);
        expect(relabeled.settledTurns[1]?.finalReply?.label).toBe("kept");
    });

    it("has no live turn while an open run has no path yet", () => {
        expect(
            selectConversation({
                messages: [],
                leafId: undefined,
                live: live([]),
            }),
        ).toEqual({ settledTurns: [], liveTurn: null });
        expect(
            selectConversation({ messages, leafId: undefined, live: null }),
        ).toEqual({ settledTurns: [], liveTurn: null });
    });
});

describe("resolveActivePath and settledLeafId", () => {
    it("walks from the leaf to the root, preferring partial messages", () => {
        const partialA2 = assistant("a2", "u2", {
            status: MessageStatus.UNSPECIFIED,
        });
        const tool = message("tool-call:c1", MessageRole.TOOL, "a2", {
            status: MessageStatus.UNSPECIFIED,
        });

        expect(
            resolveActivePath(messages, [partialA2], "a2").map((m) => m.id),
        ).toEqual(["orphan", "u1", "a1", "u2", "a2"]);
        expect(resolveActivePath(messages, [partialA2], "a2").at(-1)).toBe(
            partialA2,
        );
        expect(resolveActivePath(messages, [], "unknown")).toEqual([]);
        expect(settledLeafId("tool-call:c1", [partialA2, tool])).toBe("u2");
        expect(settledLeafId("a1", [tool])).toBe("a1");
    });
});

const turn = (
    finalReply: Message | undefined,
    open = false,
): ConversationTurn => ({
    id: "u1",
    userMessage: u1,
    finalReply,
    steps: [],
    open,
});

describe("replyState", () => {
    it("shows an open turn streaming and a closed one by its final reply", () => {
        expect(replyState(turn(a1, true))).toBe("streaming");
        expect(replyState(turn(undefined))).toBeUndefined();
        expect(replyState(turn(a1))).toBe("done");
        expect(
            replyState(
                turn(assistant("x", "u1", { status: MessageStatus.ABORTED })),
            ),
        ).toBe("aborted");
        expect(
            replyState(
                turn(assistant("x", "u1", { status: MessageStatus.ERROR })),
            ),
        ).toBe("error");
    });
});
