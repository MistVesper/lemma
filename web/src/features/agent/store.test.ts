import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { stopSessionStatusWatch } from "@/features/session";
import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { ListMessagesReply } from "@/gen/wire/ListMessagesReply";
import type { Message } from "@/gen/wire/Message";
import type { SendInputReply } from "@/gen/wire/SendInputReply";
import type { SendInputRequest } from "@/gen/wire/SendInputRequest";
import type { Session } from "@/gen/wire/Session";
import type { SessionFrame } from "@/gen/wire/SessionFrame";
import type { WatchSessionRequest } from "@/gen/wire/WatchSessionRequest";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import * as failureToast from "@/store/failure-toast";
import { frameSource, rpcFailure } from "@/testing/engine";
import type { FrameSource } from "@/testing/engine";
import {
    answer,
    eventFrame,
    question,
    stepStarted,
    textDelta,
    thinkingDelta,
    turnDone,
    turnStarted,
} from "@/testing/run-events";
import { wireSession } from "@/testing/wire";

import { forgetSession, useActiveSessionStore } from "./store";

const TARGET: TurnTarget = {
    choice: { providerId: "p1", model: "m1" },
    webSearchMode: "tool",
    params: { case: "explicit", value: {} },
};

const rpc = vi.hoisted(() => ({
    createSession: vi.fn<(req: object) => Promise<Session>>(),
    listMessages:
        vi.fn<(req: { sessionId: string }) => Promise<ListMessagesReply>>(),
    setSessionLeaf: vi.fn<(req: object) => Promise<Session>>(),
    setMessageLabel: vi.fn<(req: object) => Promise<Message>>(),
    sendInput: vi.fn<(req: SendInputRequest) => Promise<SendInputReply>>(),
    abortSession: vi.fn<(req: object) => Promise<void>>(),
    watchSession:
        vi.fn<
            (
                req: WatchSessionRequest,
                signal: AbortSignal,
            ) => AsyncIterable<SessionFrame>
        >(),
    getDraft: vi.fn<(req: { sessionId?: string }) => Promise<string>>(),
    setDraft:
        vi.fn<(req: { sessionId?: string; text: string }) => Promise<void>>(),
}));

vi.mock("@/rpc/clients", async () => {
    const { executeWith } = await import("@/testing/engine");
    return {
        agentClient: {
            execute: executeWith({
                listMessages: rpc.listMessages,
                setSessionLeaf: rpc.setSessionLeaf,
                setMessageLabel: rpc.setMessageLabel,
                sendInput: rpc.sendInput,
                abortSession: rpc.abortSession,
            }),
            watchSession: rpc.watchSession,
        },
        sessionClient: {
            createSession: rpc.createSession,
            getDraft: rpc.getDraft,
            setDraft: rpc.setDraft,
        },
    };
});

/** Two answered questions and an unanswered sibling of the second. */
const TREE: ListMessagesReply = {
    messages: [
        question("u1", "first q"),
        answer("a1", "first a", "u1"),
        question("u2", "second q", { parentId: "a1" }),
        answer("a2", "second a", "u2"),
        question("u-alt", "alt q", { parentId: "a1" }),
    ],
    leafId: "a2",
};

const state = () => useActiveSessionStore.getState();
const keys = () => state().turns.map(({ key }) => key);
const questions = () => state().turns.map((turn) => turn.question);
const lastTurn = () => state().turns.at(-1);
const phase = () => state().status.phase.case;

const openReady = async (sessionId: string, messages?: ListMessagesReply) => {
    if (messages !== undefined) {
        rpc.listMessages.mockResolvedValueOnce(messages);
    }
    state().open(sessionId);
    await vi.waitFor(() => {
        expect(phase()).toBe("ready");
    });
};

const nextSource = (): FrameSource => {
    const source = frameSource();
    rpc.watchSession.mockImplementationOnce((_request, signal) =>
        source.watch(signal),
    );
    return source;
};

const startNew = (content: string) =>
    state().startNewSession({ directory: "/work", target: TARGET, content });

beforeEach(() => {
    vi.resetAllMocks();
    rpc.listMessages.mockResolvedValue({ messages: [] });
    rpc.sendInput.mockResolvedValue({
        messageId: "u-sent",
        disposition: "started",
    });
    rpc.abortSession.mockResolvedValue();
    rpc.getDraft.mockResolvedValue("");
    rpc.setDraft.mockResolvedValue();
});

afterEach(() => {
    stopSessionStatusWatch();
    state().reset();
    useActiveSessionStore.setState({ drafts: {} });
    localStorage.clear();
    vi.useRealTimers();
    vi.restoreAllMocks();
});

describe("open", () => {
    it("loads the active path once and keeps an open session", async () => {
        state().open("s1");
        expect(phase()).toBe("loading");
        state().reset();

        await openReady("s1", TREE);
        state().open("s1");

        expect(questions()).toEqual(["first q", "second q"]);
        expect(state().status.lastModel).toEqual(TARGET.choice);
        expect(rpc.listMessages).toHaveBeenCalledTimes(2);
    });

    it("ignores the late replies of sessions left behind", async () => {
        const staleReply = Promise.withResolvers<ListMessagesReply>();
        const staleFailure = Promise.withResolvers<ListMessagesReply>();
        rpc.listMessages
            .mockReturnValueOnce(staleReply.promise)
            .mockReturnValueOnce(staleFailure.promise);
        const toast = vi.spyOn(failureToast, "showFailureToast");

        state().open("s1");
        state().open("s2");
        await openReady("s1", {
            messages: [question("u-fresh", "fresh")],
            leafId: "u-fresh",
        });
        staleReply.resolve(TREE);
        staleFailure.reject(new Error("late failure"));
        await Promise.allSettled([staleReply.promise, staleFailure.promise]);

        expect(state().sessionId).toBe("s1");
        expect(questions()).toEqual(["fresh"]);
        expect(toast).not.toHaveBeenCalled();
    });

    it("reports a failed load and loads again on request", async () => {
        rpc.listMessages.mockRejectedValueOnce(
            new RpcError(ENGINE_DISCONNECTED),
        );
        state().open("s1");
        await vi.waitFor(() => {
            expect(state().status.phase).toEqual({
                case: "loadFailed",
                value: ENGINE_DISCONNECTED,
            });
        });

        rpc.listMessages.mockResolvedValueOnce(TREE);
        state().retryLoad();

        await vi.waitFor(() => {
            expect(phase()).toBe("ready");
        });
        expect(questions()).toEqual(["first q", "second q"]);
    });

    it("watches the run under way and stops watching when another session opens", async () => {
        const source = nextSource();
        await openReady("s1", {
            messages: [question("u1", "live q")],
            leafId: "u1",
            activeMessageId: "u1",
        });
        source.push(
            eventFrame(
                1,
                turnStarted("u1", "live q"),
                stepStarted("a1", "u1"),
                textDelta("partial"),
            ),
        );
        await vi.waitFor(() => {
            expect(lastTurn()?.reply?.text).toBe("partial");
        });
        expect(lastTurn()?.state).toEqual({ case: "open" });

        await openReady("s2");

        expect(rpc.watchSession).toHaveBeenCalledOnce();
        expect(rpc.watchSession.mock.lastCall?.[1].aborted).toBe(true);
        expect(state()).toMatchObject({ sessionId: "s2", turns: [] });
        expect(state().status.run).toBeUndefined();
    });
});

describe("submit, steer, regenerate, and stop", () => {
    it("streams a reply without touching earlier turns or the key of its own", async () => {
        const source = nextSource();
        await openReady("s1", TREE);
        const earlier = [...state().turns];
        state().setDraft("s1", "third q");

        state().submit("third q", TARGET);
        const key = lastTurn()?.key;
        const status = () => state().status;
        expect(lastTurn()).toMatchObject({
            question: "third q",
            state: { case: "open" },
        });
        expect(state().drafts.s1).toBeUndefined();

        source.push(
            eventFrame(
                1,
                turnStarted("u-sent", "third q", "a2"),
                stepStarted("a3", "u-sent"),
                textDelta("Hel"),
            ),
        );
        await vi.waitFor(() => {
            expect(lastTurn()?.reply?.text).toBe("Hel");
        });
        const streamingStatus = status();
        source.push(eventFrame(4, textDelta("lo")));
        await vi.waitFor(() => {
            expect(lastTurn()?.reply?.text).toBe("Hello");
        });
        expect(status()).toBe(streamingStatus);
        source.push(
            eventFrame(
                5,
                ...turnDone(
                    question("u-sent", "third q", { parentId: "a2" }),
                    answer("a3", "Hello", "u-sent"),
                ),
            ),
        );
        await vi.waitFor(() => {
            expect(status().run).toBeUndefined();
        });

        expect(lastTurn()).toMatchObject({
            key,
            questionId: "u-sent",
            state: { case: "done" },
        });
        expect(state().turns.slice(0, 2)).toEqual(earlier);
        expect(state().turns[0]).toBe(earlier[0]);
        expect(state().turns[1]).toBe(earlier[1]);
        expect(rpc.sendInput).toHaveBeenCalledExactlyOnceWith({
            sessionId: "s1",
            content: "third q",
            ...TARGET.choice,
            webSearchMode: "tool",
            params: { case: "explicit", value: {} },
            delivery: "start",
            branch: { case: "activeLeaf" },
        });
    });

    it("returns a failed message to an empty composer only", async () => {
        const toast = vi.spyOn(failureToast, "showFailureToast");
        await openReady("s1", TREE);
        rpc.sendInput.mockRejectedValueOnce(rpcFailure("internal"));
        state().submit("precious", TARGET);
        await vi.waitFor(() => {
            expect(state().drafts.s1).toBe("precious");
        });
        expect(questions()).toEqual(["first q", "second q"]);
        expect(toast).toHaveBeenCalledOnce();

        const sending = Promise.withResolvers<SendInputReply>();
        rpc.sendInput.mockReturnValueOnce(sending.promise);
        state().submit("precious", TARGET);
        state().setDraft("s1", "typed while sending");
        sending.reject(rpcFailure("internal"));
        await vi.waitFor(() => {
            expect(toast).toHaveBeenCalledTimes(2);
        });
        expect(state().drafts.s1).toBe("typed while sending");
    });

    it("queues follow-ups and steers the running turn", async () => {
        nextSource().push(
            eventFrame(1, turnStarted("u-sent", "run"), {
                case: "queueUpdated",
                value: [
                    {
                        messageId: "q1",
                        content: "later",
                        providerId: "p1",
                        model: "m1",
                        delivery: "followUp",
                    },
                ],
            }),
        );
        await openReady("s1");
        state().submit("run", TARGET);
        await vi.waitFor(() => {
            expect(state().status.run?.queuedCount).toBe(1);
        });

        rpc.sendInput.mockResolvedValue({
            messageId: "q2",
            disposition: "queuedSteer",
        });
        state().steer("now", TARGET);
        state().submit("after", TARGET);

        await vi.waitFor(() => {
            expect(
                rpc.sendInput.mock.calls.map(([{ content, delivery }]) => [
                    content,
                    delivery,
                ]),
            ).toEqual([
                ["run", "start"],
                ["now", "steer"],
                ["after", "followUp"],
            ]);
        });
    });

    it("asks an earlier question again beside its first answer", async () => {
        nextSource();
        await openReady("s1", TREE);

        state().regenerate("u1", TARGET);

        await vi.waitFor(() => {
            expect(rpc.sendInput).toHaveBeenCalledOnce();
        });
        expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
            content: "first q",
            branch: { case: "root" },
        });
        expect(questions()).toEqual(["first q"]);
    });

    it("keeps a stopped turn open until the engine ends it and reports a failed stop", async () => {
        const toast = vi.spyOn(failureToast, "showFailureToast");
        const source = nextSource();
        await openReady("s1");
        state().submit("run", TARGET);
        source.push(
            eventFrame(
                1,
                turnStarted("u-sent", "run"),
                stepStarted("a1", "u-sent"),
                textDelta("partial"),
            ),
        );
        await vi.waitFor(() => {
            expect(lastTurn()?.reply?.text).toBe("partial");
        });

        rpc.abortSession.mockRejectedValueOnce(rpcFailure("internal"));
        state().stop();
        await vi.waitFor(() => {
            expect(toast).toHaveBeenCalledOnce();
        });
        state().stop();
        await vi.waitFor(() => {
            expect(rpc.abortSession).toHaveBeenCalledTimes(2);
        });
        expect(lastTurn()?.state).toEqual({ case: "open" });

        source.push(eventFrame(4, { case: "turnAborted" }));
        await vi.waitFor(() => {
            expect(lastTurn()?.state).toEqual({ case: "aborted" });
        });
    });
});

describe("watch", () => {
    it("resumes a broken watch behind the last event after the delay", async () => {
        const broken = nextSource();
        await openReady("s1");
        state().submit("hi", TARGET);
        broken.push(
            eventFrame(
                1,
                turnStarted("u-sent", "hi"),
                stepStarted("a1", "u-sent"),
                textDelta("Hel"),
            ),
        );
        await vi.waitFor(() => {
            expect(lastTurn()?.reply?.text).toBe("Hel");
        });

        vi.useFakeTimers();
        const resumed = nextSource();
        broken.fail(new RpcError(ENGINE_DISCONNECTED));
        await vi.advanceTimersByTimeAsync(499);
        expect(state().status.run?.reconnecting).toBe(true);
        expect(rpc.watchSession).toHaveBeenCalledOnce();
        resumed.push(
            eventFrame(
                4,
                textDelta("lo"),
                ...turnDone(
                    question("u-sent", "hi"),
                    answer("a1", "Hello", "u-sent"),
                ),
            ),
        );
        await vi.advanceTimersByTimeAsync(1);

        expect(rpc.watchSession.mock.lastCall?.[0]).toEqual({
            sessionId: "s1",
            afterSeq: 3,
            epoch: 1,
        });
        expect(lastTurn()).toMatchObject({
            state: { case: "done" },
            reply: { text: "Hello" },
        });
    });

    it("drops the pending retry of a closed session", async () => {
        const broken = nextSource();
        await openReady("s1");
        state().submit("hi", TARGET);
        await vi.waitFor(() => {
            expect(rpc.watchSession).toHaveBeenCalledOnce();
        });
        vi.useFakeTimers();
        broken.end();
        await vi.advanceTimersByTimeAsync(0);

        state().open("s2");
        await vi.advanceTimersByTimeAsync(60_000);

        expect(rpc.watchSession).toHaveBeenCalledOnce();
    });

    it("fails the turn when the engine refuses the watch", async () => {
        nextSource().fail(rpcFailure("session_not_found"));
        await openReady("s1");

        state().submit("hi", TARGET);

        await vi.waitFor(() => {
            expect(lastTurn()?.state).toMatchObject({
                case: "failed",
                value: { value: { reason: "session_not_found" } },
            });
        });
        expect(rpc.watchSession).toHaveBeenCalledOnce();
        expect(state().status.run).toBeUndefined();
    });
});

describe("tree, rewind, labels, and inspection", () => {
    it("selects a branch and reads the tree again only after it changed", async () => {
        await openReady("s1", TREE);
        const rows = state().tree();
        expect(rows.map(({ id }) => id)).toEqual([
            "u1",
            "a1",
            "u2",
            "a2",
            "u-alt",
        ]);
        expect(state().tree()).toBe(rows);

        rpc.setSessionLeaf.mockResolvedValueOnce(
            wireSession({ id: "s1", leafId: "a1" }),
        );
        state().selectLeaf("a1");
        await vi.waitFor(() => {
            expect(questions()).toEqual(["first q"]);
        });
        rpc.setMessageLabel.mockResolvedValueOnce({
            ...question("u1", "first q"),
            label: "pinned",
        });
        state().setLabel("u1", "pinned");
        await vi.waitFor(() => {
            expect(state().tree()[0]?.label).toBe("pinned");
        });

        expect(rpc.setSessionLeaf).toHaveBeenCalledExactlyOnceWith({
            sessionId: "s1",
            leafId: "a1",
        });
        expect(state().tree()).not.toBe(rows);
        state().reset();
        expect(state().tree()).toEqual([]);
    });

    it("moves the draft aside for a rewind and brings it back on cancel and on close", async () => {
        await openReady("s1", TREE);
        state().setDraft("s1", "unsent thought");

        state().rewind("u2");
        expect(state().drafts.s1).toBe("second q");
        expect(state().status.dock).toEqual({ case: "rewinding" });
        state().rewind("u1");
        expect(state().drafts.s1).toBe("first q");
        state().cancelRewind();
        expect(state().drafts.s1).toBe("unsent thought");
        expect(keys()).toHaveLength(2);

        state().rewind("u1");
        await openReady("s2");
        expect(state().drafts).toEqual({ s1: "unsent thought" });
    });

    it("follows the detail of the inspected step while it streams", async () => {
        const source = nextSource();
        await openReady("s1");
        state().submit("think", TARGET);
        source.push(
            eventFrame(
                1,
                turnStarted("u-sent", "think"),
                stepStarted("a1", "u-sent"),
                thinkingDelta("One"),
            ),
        );
        await vi.waitFor(() => {
            expect(lastTurn()?.steps).toHaveLength(1);
        });

        state().inspect("a1:0");
        expect(state().inspectedDetail).toEqual({
            case: "prose",
            value: "One",
        });
        source.push(eventFrame(4, thinkingDelta(", two")));
        await vi.waitFor(() => {
            expect(state().inspectedDetail).toEqual({
                case: "prose",
                value: "One, two",
            });
        });

        state().inspect(null);
        expect(state()).toMatchObject({
            inspectedStepId: null,
            inspectedDetail: null,
        });
    });
});

describe("startNewSession", () => {
    beforeEach(() => {
        rpc.createSession.mockResolvedValue(wireSession({ id: "s-new" }));
        localStorage.setItem(
            "lemma.request",
            JSON.stringify({ webSearchMode: "off", params: {} }),
        );
        state().setDraft("", "hello world");
    });

    it("moves the home choices to the created session and asks its first question", async () => {
        nextSource().push(
            eventFrame(
                1,
                turnStarted("u-sent", "hello world"),
                stepStarted("a1", "u-sent"),
                ...turnDone(
                    question("u-sent", "hello world"),
                    answer("a1", "welcome", "u-sent"),
                ),
            ),
        );

        await expect(startNew("hello world")).resolves.toBe("s-new");
        await vi.waitFor(() => {
            expect(lastTurn()?.state).toEqual({ case: "done" });
        });

        expect(rpc.createSession).toHaveBeenCalledWith({ directory: "/work" });
        expect(state().sessionId).toBe("s-new");
        expect(state().drafts).toEqual({});
        expect(lastTurn()?.reply?.text).toBe("welcome");
        expect(localStorage.getItem("lemma.request")).toBeNull();
        expect(localStorage.getItem("lemma.request.s-new")).not.toBeNull();
    });

    it("returns a first question that failed to the created session", async () => {
        rpc.sendInput.mockRejectedValueOnce(rpcFailure("internal"));

        await startNew("hello world");

        await vi.waitFor(() => {
            expect(state().drafts).toEqual({ "s-new": "hello world" });
        });
        expect(state().turns).toEqual([]);
    });

    it("keeps the home draft when no session is created", async () => {
        rpc.createSession.mockRejectedValueOnce(rpcFailure("internal"));

        await expect(startNew("hello world")).rejects.toThrow("internal");

        expect(state().drafts).toEqual({ "": "hello world" });
        expect(state().sessionId).toBeNull();
    });
});

describe("drafts", () => {
    it("loads the stored draft of an empty composer and keeps a local draft over a stored copy", async () => {
        rpc.getDraft
            .mockResolvedValueOnce("stored")
            .mockResolvedValueOnce("older copy");

        await state().loadDraft("load-empty");
        state().setDraft("load-local", "local");
        state().flushDrafts();
        await state().loadDraft("load-local");

        expect(state().drafts).toEqual({
            "load-empty": "stored",
            "load-local": "local",
        });
        expect(rpc.getDraft.mock.calls).toEqual([
            [{ sessionId: "load-empty" }],
            [{ sessionId: "load-local" }],
        ]);
    });

    it("forgets a deleted session with its rewind, draft, and choices", async () => {
        localStorage.setItem("lemma.request.s1", "{}");
        await openReady("s1", TREE);
        state().setDraft("", "home draft");
        state().setDraft("s1", "unsent");
        state().rewind("u1");

        forgetSession("s1");
        forgetSession("missing");

        expect(state()).toMatchObject({
            sessionId: null,
            turns: [],
            drafts: { "": "home draft" },
        });
        expect(state().drafts).not.toHaveProperty("s1");
        expect(localStorage.getItem("lemma.request.s1")).toBeNull();
    });
});
