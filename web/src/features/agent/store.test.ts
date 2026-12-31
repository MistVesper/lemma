import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { TurnTarget } from "@/gen/surface/TurnTarget";
import type { ListMessagesReply } from "@/gen/wire/ListMessagesReply";
import type { Message } from "@/gen/wire/Message";
import type { Request } from "@/gen/wire/Request";
import type { SendInputReply } from "@/gen/wire/SendInputReply";
import type { SendInputRequest } from "@/gen/wire/SendInputRequest";
import type { Session } from "@/gen/wire/Session";
import type { SessionFrame } from "@/gen/wire/SessionFrame";
import type { SessionSettings } from "@/gen/wire/SessionSettings";
import type { WatchSessionRequest } from "@/gen/wire/WatchSessionRequest";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import * as failureToast from "@/store/failure-toast";
import type { FollowedSessionEvent } from "@/store/followed-session-event";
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
import { wireMessages, wireSession } from "@/testing/wire";

import type { FollowSession } from "./active-session-state";
import { EMPTY_SESSION_SETTINGS } from "./session-request";
import { forgetSession, useActiveSessionStore } from "./store";

const TARGET: TurnTarget = {
    choice: { endpointId: "p1:openai-chat-completions", model: "m1" },
    webSearchMode: "tool",
    params: { case: "explicit", value: {} },
};

const rpc = vi.hoisted(() => ({
    listMessages:
        vi.fn<(req: { sessionId: string }) => Promise<ListMessagesReply>>(),
    setSessionLeaf: vi.fn<(req: object) => Promise<Session>>(),
    setMessageLabel: vi.fn<(req: object) => Promise<Message>>(),
    sendInput: vi.fn<(req: SendInputRequest) => Promise<SendInputReply>>(),
    abortSession: vi.fn<(req: object) => Promise<void>>(),
    takeControl: vi.fn<(req: { sessionId: string }) => Promise<Session>>(),
    releaseControl: vi.fn<(req: { sessionId: string }) => Promise<void>>(),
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
    getSessionSettings:
        vi.fn<(req: { sessionId?: string }) => Promise<SessionSettings>>(),
    setSessionSettings:
        vi.fn<
            (req: {
                sessionId?: string;
                settings: SessionSettings;
            }) => Promise<void>
        >(),
}));

const loadSignals = vi.hoisted((): (AbortSignal | undefined)[] => []);

const createSession = vi.fn<(settings?: SessionSettings) => Promise<string>>();

vi.mock("@/rpc/clients", async () => {
    const { executeWith } = await import("@/testing/engine");
    const execute = executeWith({
        listMessages: rpc.listMessages,
        setSessionLeaf: rpc.setSessionLeaf,
        setMessageLabel: rpc.setMessageLabel,
        sendInput: rpc.sendInput,
        abortSession: rpc.abortSession,
        takeControl: rpc.takeControl,
        releaseControl: rpc.releaseControl,
    });
    return {
        agentClient: {
            execute: (request: Request, signal?: AbortSignal) => {
                if (request.method === "listMessages") {
                    loadSignals.push(signal);
                }
                return execute(request);
            },
            watchSession: rpc.watchSession,
        },
        sessionClient: {
            getDraft: rpc.getDraft,
            setDraft: rpc.setDraft,
            getSessionSettings: rpc.getSessionSettings,
            setSessionSettings: rpc.setSessionSettings,
        },
    };
});

/** Two answered questions and an unanswered sibling of the second. */
const TREE = wireMessages({
    messages: [
        question("u1", "first q"),
        answer("a1", "first a", "u1"),
        question("u2", "second q", { parentId: "a1" }),
        answer("a2", "second a", "u2"),
        question("u-alt", "alt q", { parentId: "a1" }),
    ],
    leafId: "a2",
});

const followers = new Set<{
    sessionId: string;
    onEvent: (event: FollowedSessionEvent) => void;
}>();

const followSession: FollowSession = (sessionId, onEvent) => {
    const entry = { sessionId, onEvent };
    followers.add(entry);
    return () => {
        followers.delete(entry);
    };
};

const state = () => useActiveSessionStore.getState();
const openId = () => {
    const { openSession } = state();
    return openSession.case === "open" ? openSession.sessionId : null;
};
const keys = () => state().turns.map(({ key }) => key);
const questions = () => state().turns.map((turn) => turn.question);
const lastTurn = () => state().turns.at(-1);
const phase = () => state().status.phase.case;

const openReady = async (sessionId: string, messages?: ListMessagesReply) => {
    if (messages !== undefined) {
        rpc.listMessages.mockResolvedValueOnce(messages);
    }
    state().open(sessionId, followSession);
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

const DEFAULT_NEW_SETTINGS: SessionSettings = {
    webSearchMode: "off",
    params: {},
};

const startNew = (
    content: string,
    { signal } = new AbortController(),
    settings: SessionSettings = DEFAULT_NEW_SETTINGS,
    submittedSettings: SessionSettings = settings,
) =>
    state().startNewSession({
        createSession,
        followSession,
        target: TARGET,
        settings,
        submittedSettings,
        content,
        signal,
    });

/** Lists `s1` as another client left it, under fake timers. */
const listElsewhere = async (row: Partial<Session>) => {
    const session = wireSession({ id: "s1", control: "elsewhere", ...row });
    for (const follower of followers) {
        if (follower.sessionId === session.id) {
            follower.onEvent({ case: "updated", session });
        }
    }
    await vi.advanceTimersByTimeAsync(0);
};
const control = () => state().status.control;
const savedTexts = () => rpc.setDraft.mock.calls.map(([{ text }]) => text);

beforeEach(() => {
    vi.resetAllMocks();
    loadSignals.length = 0;
    rpc.listMessages.mockResolvedValue(wireMessages());
    rpc.sendInput.mockResolvedValue({
        messageId: "u-sent",
        disposition: "started",
    });
    rpc.abortSession.mockResolvedValue();
    rpc.getDraft.mockResolvedValue("");
    rpc.setDraft.mockResolvedValue();
    rpc.getSessionSettings.mockResolvedValue(EMPTY_SESSION_SETTINGS);
    rpc.setSessionSettings.mockResolvedValue();
    rpc.releaseControl.mockResolvedValue();
});

afterEach(() => {
    state().reset();
    followers.clear();
    for (const sessionKey of ["", "s1", "s2", "s-new"]) {
        forgetSession(sessionKey);
    }
    useActiveSessionStore.setState({ drafts: {}, sessionSettings: {} });
    localStorage.clear();
    vi.useRealTimers();
    vi.restoreAllMocks();
});

describe("open", () => {
    it("loads the active path once and keeps an open session", async () => {
        state().open("s1", followSession);
        expect(phase()).toBe("loading");
        state().reset();

        await openReady("s1", TREE);
        state().open("s1", followSession);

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

        state().open("s1", followSession);
        state().open("s2", followSession);
        await openReady(
            "s1",
            wireMessages({
                messages: [question("u-fresh", "fresh")],
                leafId: "u-fresh",
            }),
        );
        staleReply.resolve(TREE);
        staleFailure.reject(new Error("late failure"));
        await Promise.allSettled([staleReply.promise, staleFailure.promise]);

        expect(openId()).toBe("s1");
        expect(questions()).toEqual(["fresh"]);
        expect(toast).not.toHaveBeenCalled();
    });

    it("reports a failed load and loads again on request", async () => {
        rpc.listMessages.mockRejectedValueOnce(
            new RpcError(ENGINE_DISCONNECTED),
        );
        state().open("s1", followSession);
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
        await openReady(
            "s1",
            wireMessages({
                messages: [question("u1", "live q")],
                leafId: "u1",
                activeMessageId: "u1",
            }),
        );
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
        expect(state()).toMatchObject({
            openSession: { case: "open", sessionId: "s2" },
            turns: [],
        });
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
                        endpointId: "p1:openai-chat-completions",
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

        state().open("s2", followSession);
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

        state().reset();
        state().setDraft("", "new session draft");
        state().rewind("u1");
        expect(state().drafts[""]).toBe("new session draft");
        expect(state().status.dock).toBeUndefined();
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

        state().openStep("a1:0");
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

        state().closePane();
        expect(state()).toMatchObject({
            rightPane: null,
            inspectedDetail: null,
        });
    });
});

describe("startNewSession", () => {
    beforeEach(() => {
        createSession.mockResolvedValue("s-new");
        state().setSessionSettings("", { webSearchMode: "off", params: {} });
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

        await expect(startNew("hello world")).resolves.toEqual({
            case: "opened",
            sessionId: "s-new",
        });
        await vi.waitFor(() => {
            expect(lastTurn()?.state).toEqual({ case: "done" });
        });

        expect(createSession).toHaveBeenCalledExactlyOnceWith({
            webSearchMode: "off",
            params: {},
        });
        expect(openId()).toBe("s-new");
        expect(state().drafts).toEqual({});
        expect(lastTurn()?.reply?.text).toBe("welcome");
        expect(state().sessionSettings[""]).toBeUndefined();
        expect(state().sessionSettings["s-new"]).toEqual({
            webSearchMode: "off",
            params: {},
        });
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
        createSession.mockRejectedValueOnce(rpcFailure("internal"));

        await expect(startNew("hello world")).rejects.toThrow("internal");

        expect(state().drafts).toEqual({ "": "hello world" });
        expect(state().openSession).toEqual({ case: "closed" });
    });

    it("opens the created session although an earlier one was left open", async () => {
        await openReady("s1");

        await expect(startNew("hello world")).resolves.toMatchObject({
            case: "opened",
        });

        expect(openId()).toBe("s-new");
    });

    it("asks unseen and frees the session once the user left the stage", async () => {
        const creating = Promise.withResolvers<string>();
        createSession.mockReturnValueOnce(creating.promise);
        const attempt = new AbortController();
        const outcome = startNew("hello world", attempt);
        expect(state().drafts).toEqual({ "": "hello world" });

        attempt.abort();
        creating.resolve("s-new");

        await expect(outcome).resolves.toEqual({
            case: "abandoned",
            sessionId: "s-new",
        });
        expect(state().openSession).toEqual({ case: "closed" });
        expect(state().drafts).toEqual({});
        expect(rpc.listMessages).not.toHaveBeenCalled();
        expect(rpc.sendInput).toHaveBeenCalledExactlyOnceWith({
            sessionId: "s-new",
            content: "hello world",
            ...TARGET.choice,
            webSearchMode: "tool",
            params: { case: "explicit", value: {} },
            delivery: "start",
            branch: { case: "activeLeaf" },
        });
        expect(rpc.releaseControl).toHaveBeenCalledExactlyOnceWith({
            sessionId: "s-new",
        });
        expect(state().sessionSettings[""]).toBeUndefined();
        expect(state().sessionSettings["s-new"]).toEqual(DEFAULT_NEW_SETTINGS);
    });

    it("leaves another open session and a newer home draft alone", async () => {
        const creating = Promise.withResolvers<string>();
        createSession.mockReturnValueOnce(creating.promise);
        const outcome = startNew("hello world");

        await openReady("s1");
        state().setDraft("", "a fresh idea");
        creating.resolve("s-new");

        await expect(outcome).resolves.toMatchObject({ case: "abandoned" });
        expect(openId()).toBe("s1");
        expect(state().drafts).toEqual({ "": "a fresh idea" });
        expect(state().sessionSettings[""]).toEqual(DEFAULT_NEW_SETTINGS);
        expect(state().sessionSettings["s-new"]).toEqual(DEFAULT_NEW_SETTINGS);
    });

    it("keeps an unseen question that failed as the draft of its session", async () => {
        const toast = vi.spyOn(failureToast, "showFailureToast");
        const attempt = new AbortController();
        const failure = rpcFailure("internal");
        rpc.sendInput.mockRejectedValueOnce(failure);
        const order: string[] = [];
        rpc.setDraft.mockImplementation(({ text }) => {
            order.push(`save ${text}`);
            return Promise.resolve();
        });
        rpc.releaseControl.mockImplementation(() => {
            order.push("free");
            return Promise.reject(failure);
        });

        attempt.abort();
        await startNew("hello world", attempt);

        expect(toast.mock.calls.map(([error]) => error)).toEqual([failure]);
        expect(state().drafts).toEqual({ "s-new": "hello world" });
        expect(order).toEqual(["save ", "save hello world", "free"]);
    });
});

describe("drafts", () => {
    it("takes the stored draft unless the local one could not be saved", async () => {
        vi.spyOn(failureToast, "showFailureTextToast");
        rpc.getDraft.mockResolvedValue("stored");

        await state().loadDraft("load-empty");
        state().setDraft("load-saved", "saved");
        await state().loadDraft("load-saved");
        rpc.setDraft.mockRejectedValueOnce(rpcFailure("internal"));
        state().setDraft("load-unsaved", "unsaved");
        await state().loadDraft("load-unsaved");

        expect(state().drafts).toEqual({
            "load-empty": "stored",
            "load-saved": "stored",
            "load-unsaved": "unsaved",
        });
        expect(rpc.setDraft.mock.calls).toEqual([
            [{ sessionId: "load-saved", text: "saved" }],
            [{ sessionId: "load-unsaved", text: "unsaved" }],
        ]);
    });

    it("forgets a deleted session with its rewind, draft, and choices", async () => {
        await openReady("s1", TREE);
        state().setDraft("", "home draft");
        state().setDraft("s1", "unsent");
        state().setSessionSettings("s1", DEFAULT_NEW_SETTINGS);
        state().rewind("u1");

        forgetSession("s1");
        forgetSession("missing");

        expect(state()).toMatchObject({
            openSession: { case: "deleted", sessionId: "s1" },
            turns: [],
            drafts: { "": "home draft" },
        });
        expect(state().drafts).not.toHaveProperty("s1");
        expect(state().sessionSettings["s1"]).toBeUndefined();
    });
});

describe("control", () => {
    beforeEach(() => {
        vi.useFakeTimers();
    });

    afterEach(() => {
        vi.useRealTimers();
        state().reset();
    });

    it("mirrors the draft of the client in control and saves again once it took over", async () => {
        await openReady(
            "s1",
            wireMessages({ control: "elsewhere", draft: "theirs" }),
        );
        expect(control()).toBe("observing");
        expect(state().drafts.s1).toBe("theirs");
        await listElsewhere({ draft: "theirs, longer" });
        expect(state().drafts.s1).toBe("theirs, longer");
        await listElsewhere({ draft: "" });
        expect(state().drafts.s1).toBeUndefined();

        const taking = Promise.withResolvers<Session>();
        rpc.takeControl.mockReturnValueOnce(taking.promise);
        state().takeControl();
        expect(control()).toBe("takingControl");
        taking.resolve(wireSession({ id: "s1", draft: "" }));
        await vi.advanceTimersByTimeAsync(1000);
        expect(control()).toBe("active");
        expect(rpc.takeControl).toHaveBeenCalledExactlyOnceWith({
            sessionId: "s1",
        });
        expect(rpc.setDraft).not.toHaveBeenCalled();

        state().setDraft("s1", "mine");
        await vi.advanceTimersByTimeAsync(300);
        expect(savedTexts()).toEqual(["mine"]);
    });

    it("drops an unsaved draft and hides a refused save when another client takes over", async () => {
        const toast = vi.spyOn(failureToast, "showFailureTextToast");
        const saving = Promise.withResolvers<undefined>();
        rpc.setDraft.mockReturnValueOnce(saving.promise);
        await openReady("s1", wireMessages());
        state().setDraft("s1", "mine");
        await vi.advanceTimersByTimeAsync(300);
        state().setDraft("s1", "mine, longer");

        await listElsewhere({ draft: "theirs" });
        saving.reject(rpcFailure("session_controlled_elsewhere"));
        await vi.advanceTimersByTimeAsync(1000);

        expect(control()).toBe("observing");
        expect(state().drafts.s1).toBe("theirs");
        expect(savedTexts()).toEqual(["mine"]);
        expect(toast).not.toHaveBeenCalled();
    });

    it("saves a refused draft again once this client regained control", async () => {
        const toast = vi.spyOn(failureToast, "showFailureTextToast");
        await openReady("s1", wireMessages());
        rpc.setDraft.mockRejectedValueOnce(
            rpcFailure("session_controlled_elsewhere"),
        );
        state().setDraft("s1", "mine");
        await vi.advanceTimersByTimeAsync(300);
        expect(savedTexts()).toEqual(["mine"]);

        rpc.takeControl.mockResolvedValueOnce(wireSession({ id: "s1" }));
        await listElsewhere({ control: "free" });
        expect(rpc.takeControl).toHaveBeenCalledOnce();
        expect(control()).toBe("active");
        state().setDraft("s1", "mine");
        await vi.advanceTimersByTimeAsync(300);

        expect(savedTexts()).toEqual(["mine", "mine"]);
        expect(toast).not.toHaveBeenCalled();
    });

    it("sends no draft of a session forgotten during the quiet period", async () => {
        await openReady("s1");
        state().setDraft("s1", "unsent");

        forgetSession("s1");
        await vi.advanceTimersByTimeAsync(1000);

        expect(state().drafts).toEqual({});
        expect(rpc.setDraft).not.toHaveBeenCalled();
    });

    it("stops a run it only observes and leaves without freeing the session", async () => {
        const source = nextSource();
        await openReady(
            "s1",
            wireMessages({
                messages: [question("u1", "live q")],
                leafId: "u1",
                activeMessageId: "u1",
                control: "elsewhere",
            }),
        );
        source.push(eventFrame(1, turnStarted("u1", "live q")));
        await vi.advanceTimersByTimeAsync(0);

        state().stop();
        state().reset();
        await vi.advanceTimersByTimeAsync(0);

        expect(rpc.abortSession).toHaveBeenCalledExactlyOnceWith({
            sessionId: "s1",
        });
        expect(rpc.releaseControl).not.toHaveBeenCalled();
    });

    it("frees a session behind its last draft unless it opens again", async () => {
        const order: string[] = [];
        rpc.setDraft.mockImplementation(({ text }) => {
            order.push(`save ${text}`);
            return Promise.resolve();
        });
        rpc.releaseControl.mockImplementation(({ sessionId }) => {
            order.push(`free ${sessionId}`);
            return Promise.resolve();
        });
        await openReady("s1");
        state().setDraft("s1", "last words");
        await openReady("s2");
        await vi.advanceTimersByTimeAsync(0);
        expect(order).toEqual(["save last words", "free s1"]);

        state().open("s1", followSession);
        state().open("s2", followSession);
        await vi.advanceTimersByTimeAsync(0);
        expect(order.slice(2)).toEqual(["free s1"]);
    });

    it("drops a session another client deleted without touching the engine", async () => {
        useActiveSessionStore.setState({
            sessionSettings: { s1: DEFAULT_NEW_SETTINGS },
        });
        nextSource();
        await openReady(
            "s1",
            wireMessages({
                messages: [question("u1", "live q")],
                leafId: "u1",
                activeMessageId: "u1",
            }),
        );
        state().setDraft("s1", "unsent");
        state().togglePane("tree");

        for (const follower of followers) {
            follower.onEvent({ case: "deleted" });
        }
        await vi.advanceTimersByTimeAsync(1000);

        expect(state()).toMatchObject({
            openSession: { case: "deleted", sessionId: "s1" },
            turns: [],
            rightPane: null,
            drafts: {},
        });
        expect(followers.size).toBe(0);
        expect(rpc.watchSession.mock.lastCall?.[1].aborted).toBe(true);
        expect(state().sessionSettings["s1"]).toBeUndefined();

        await openReady("s2");
        expect(openId()).toBe("s2");
        expect(rpc.setDraft).not.toHaveBeenCalled();
        expect(rpc.releaseControl).not.toHaveBeenCalled();
    });

    it("aborts an unfinished first load and frees the session at once when leaving", async () => {
        const pending = Promise.withResolvers<ListMessagesReply>();
        rpc.listMessages.mockReturnValueOnce(pending.promise);

        state().open("s1", followSession);
        state().open("s2", followSession);
        await vi.advanceTimersByTimeAsync(0);

        expect(loadSignals[0]?.aborted).toBe(true);
        expect(rpc.releaseControl).toHaveBeenCalledExactlyOnceWith({
            sessionId: "s1",
        });

        pending.resolve(TREE);
        await vi.advanceTimersByTimeAsync(0);

        expect(rpc.releaseControl).toHaveBeenCalledTimes(1);
        expect(state()).toMatchObject({
            openSession: { case: "open", sessionId: "s2" },
            turns: [],
        });
    });

    it("explains an edit it cannot make and leaves the session as it is", async () => {
        const toast = vi.spyOn(failureToast, "showFailureToast");
        await openReady("s1", { ...TREE, control: "elsewhere" });

        state().setLabel("a1", "pinned");
        state().regenerate("u1", TARGET);

        const refused: unknown = expect.objectContaining({
            failure: rpcFailure("session_controlled_elsewhere").failure,
        });
        expect(toast.mock.calls.map(([error]) => error)).toEqual([
            refused,
            refused,
        ]);
        expect(rpc.setMessageLabel).not.toHaveBeenCalled();
        expect(rpc.sendInput).not.toHaveBeenCalled();
        expect(questions()).toEqual(["first q", "second q"]);
    });
});
