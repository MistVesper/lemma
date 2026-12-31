import {
    act,
    fireEvent,
    render,
    screen,
    waitFor,
    within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { Failure } from "@/gen/wire/Failure";
import type { ListMessagesReply } from "@/gen/wire/ListMessagesReply";
import type { Message } from "@/gen/wire/Message";
import type { SendInputReply } from "@/gen/wire/SendInputReply";
import type { SendInputRequest } from "@/gen/wire/SendInputRequest";
import type { Session } from "@/gen/wire/Session";
import type { SessionFrame } from "@/gen/wire/SessionFrame";
import type { SessionSettings } from "@/gen/wire/SessionSettings";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import type { FollowedSessionEvent } from "@/store/followed-session-event";
import { loadFailed, LOADING, ready } from "@/store/loaded-hook";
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
import {
    wireCapabilities,
    wireMessage,
    wireMessages,
    wireModel,
    wireModelWithoutWindow,
    wireProvider,
    wireSession,
} from "@/testing/wire";
import * as formatDurationModule from "@/ui/lib/format-duration";
import { toast, Toaster } from "@/ui/primitives/sonner";
import { TooltipProvider } from "@/ui/primitives/tooltip";

import type { FollowSession } from "../active-session-state";
import { EMPTY_SESSION_SETTINGS } from "../session-request";
import { forgetSession, useActiveSessionStore } from "../store";
import { ActiveSessionView } from "./ActiveSessionView";
import * as composerModule from "./SessionComposer";

const rpc = vi.hoisted(() => ({
    listMessages:
        vi.fn<(req: { sessionId: string }) => Promise<ListMessagesReply>>(),
    setSessionLeaf: vi.fn<(req: { leafId?: string }) => Promise<Session>>(),
    setMessageLabel: vi.fn<(req: object) => Promise<Message>>(),
    sendInput: vi.fn<(req: SendInputRequest) => Promise<SendInputReply>>(),
    abortSession: vi.fn<(req: object) => Promise<void>>(),
    takeControl: vi.fn<(req: object) => Promise<Session>>(),
    releaseControl: vi.fn<(req: object) => Promise<void>>(),
    watchSession:
        vi.fn<
            (req: object, signal: AbortSignal) => AsyncIterable<SessionFrame>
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

vi.mock("@/rpc/clients", async () => {
    const { executeWith } = await import("@/testing/engine");
    const {
        watchSession,
        getDraft,
        setDraft,
        getSessionSettings,
        setSessionSettings,
        ...answers
    } = rpc;
    return {
        agentClient: { execute: executeWith(answers), watchSession },
        sessionClient: {
            getDraft,
            setDraft,
            getSessionSettings,
            setSessionSettings,
        },
    };
});

const PROVIDERS = [
    wireProvider({
        id: "p1",
        models: [
            wireModel({
                id: "m1",
                capabilities: wireCapabilities({ tools: true }),
                params: [
                    {
                        key: "temperature",
                        domain: { kind: "float_range", min: 0, max: 2 },
                    },
                ],
            }),
        ],
    }),
];

const history = (messages: Message[], leafId?: string): ListMessagesReply =>
    wireMessages({ messages, ...(leafId === undefined ? {} : { leafId }) });

const failed = (id: string, parentId: string, failure: Failure): Message =>
    answer(id, "", parentId, { status: "error", failure });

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

const viewOf = ({
    sessionId = "c1",
    ...props
}: Partial<ComponentProps<typeof ActiveSessionView>> = {}) => (
    <TooltipProvider delay={0}>
        <Toaster />
        <ActiveSessionView
            key={sessionId}
            sessionId={sessionId}
            providers={ready(PROVIDERS)}
            defaultModel={undefined}
            onRetryProviders={vi.fn<() => void>()}
            followSession={followSession}
            renderDirectoryControl={(editable) => (
                <output aria-label="Directory access">
                    {editable ? "editable" : "readonly"}
                </output>
            )}
            onOpenProviders={vi.fn<() => void>()}
            onOpenProvider={vi.fn<(providerId: string) => void>()}
            onNewSession={vi.fn<() => void>()}
            {...props}
        />
    </TooltipProvider>
);

const composer = () =>
    screen.getByRole<HTMLTextAreaElement>("textbox", {
        name: "Type a message…",
    });

/** Waits until the open session is loaded, which unlocks the composer. */
const composerReady = () =>
    waitFor(() => {
        expect(composer().disabled).toBe(false);
    });

const button = (name: string | RegExp) => screen.getByRole("button", { name });

const regenerateButtons = () =>
    screen.getAllByRole<HTMLButtonElement>("button", { name: "Regenerate" });

const watchNext = (): FrameSource => {
    const source = frameSource();
    rpc.watchSession.mockImplementationOnce((_request, signal) =>
        source.watch(signal),
    );
    return source;
};

const push = (source: FrameSource, ...frames: SessionFrame[]) =>
    act(async () => {
        source.push(...frames);
        await Promise.resolve();
    });

const FIRST_ASKED_AT = 1_700_000_001_000;

const toolCall = (id: string, name: string, args: object) => ({
    case: "toolCall" as const,
    value: { id, name, arguments: JSON.stringify(args) },
});

const toolResultOf = (
    id: string,
    parentId: string,
    text: string,
    toolResult: { toolCallId: string; toolName: string; isError: boolean },
    details: object,
) =>
    wireMessage({
        id,
        role: "tool",
        parentId,
        blocks: [{ case: "text", value: text }],
        toolResult: { ...toolResult, details: JSON.stringify(details) },
    });

const treePane = () => screen.queryByRole("tree", { name: "Session tree" });

/** Opens a session with one answered question. */
const renderAnswered = async (
    props: Partial<ComponentProps<typeof ActiveSessionView>> = {},
) => {
    rpc.listMessages.mockResolvedValue(
        history(
            [
                question("u1", "First", { createdAt: FIRST_ASKED_AT }),
                answer("a1", "Reply 1", "u1"),
            ],
            "a1",
        ),
    );
    const view = render(viewOf(props));
    await screen.findByText("Reply 1");
    return view;
};

/** Lists a new row of session `c1`, which another client controls. */
const listRow = (row: Partial<Session>) =>
    act(async () => {
        const session = wireSession({ id: "c1", control: "elsewhere", ...row });
        for (const follower of followers) {
            if (follower.sessionId === session.id) {
                follower.onEvent({ case: "updated", session });
            }
        }
        await Promise.resolve();
    });

beforeEach(() => {
    vi.resetAllMocks();
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1200);
    toast.dismiss();
    rpc.listMessages.mockResolvedValue(history([]));
    rpc.sendInput.mockResolvedValue({
        messageId: "u-sent",
        disposition: "started",
    });
    rpc.watchSession.mockImplementation((_request, signal) =>
        frameSource().watch(signal),
    );
    rpc.abortSession.mockResolvedValue();
    rpc.releaseControl.mockResolvedValue();
    rpc.setSessionLeaf.mockImplementation(({ leafId }) =>
        Promise.resolve(
            wireSession({
                id: "c1",
                ...(leafId === undefined ? {} : { leafId }),
            }),
        ),
    );
    rpc.getDraft.mockResolvedValue("");
    rpc.setDraft.mockResolvedValue();
    rpc.getSessionSettings.mockResolvedValue(EMPTY_SESSION_SETTINGS);
    rpc.setSessionSettings.mockResolvedValue();
});

afterEach(() => {
    act(() => {
        useActiveSessionStore.getState().reset();
        forgetSession("s1");
        forgetSession("s2");
        useActiveSessionStore.setState({ drafts: {}, sessionSettings: {} });
    });
    followers.clear();
    localStorage.clear();
    vi.restoreAllMocks();
});

it("renders loading skeleton and retryable error state when listMessages fails", async () => {
    const user = userEvent.setup();
    rpc.listMessages
        .mockRejectedValueOnce(new RpcError(ENGINE_DISCONNECTED))
        .mockResolvedValueOnce(
            history([question("u1", "Recovered turn")], "u1"),
        );

    render(viewOf());

    expect(screen.getByRole("status", { name: "Loading…" })).toBeDefined();
    expect(composer().disabled).toBe(true);
    expect(screen.queryByRole("button", { name: "Take over" })).toBeNull();
    expect(
        await screen.findByText("Connection failed. Try again."),
    ).toBeDefined();
    expect(composer().disabled).toBe(true);
    await user.click(button("Retry"));
    expect(await screen.findByText("Recovered turn")).toBeDefined();
    expect(composer().disabled).toBe(false);
});

it("keeps settled turns from re-rendering and a timeline expanded while a turn starts, streams, and ends", async () => {
    const user = userEvent.setup();
    const source = watchNext();
    await renderAnswered();
    const clockSpy = vi.spyOn(formatDurationModule, "formatClockTime");

    await user.type(composer(), "Second{Enter}");
    await push(
        source,
        eventFrame(
            1,
            turnStarted("u-sent", "Second", "a1"),
            stepStarted("a2", "u-sent"),
            thinkingDelta("Plan"),
        ),
    );
    await user.click(await screen.findByRole("button", { name: /1 step$/u }));
    for (const [index, chunk] of ["chunk-0 ", "chunk-1 "].entries()) {
        // oxlint-disable-next-line no-await-in-loop -- each frame renders before the next one arrives
        await push(source, eventFrame(4 + index, textDelta(chunk, 1)));
    }
    await screen.findByText(/chunk-1/u);
    expect(regenerateButtons().map(({ disabled }) => disabled)).toEqual([true]);

    const settledReply = answer("a2", "", "u-sent", {
        blocks: [
            { case: "thinking", value: { thinking: "Plan" } },
            { case: "text", value: "chunk-0 chunk-1 " },
        ],
    });
    await push(
        source,
        eventFrame(
            6,
            ...turnDone(
                question("u-sent", "Second", { parentId: "a1" }),
                settledReply,
            ),
        ),
    );

    await waitFor(() => {
        expect(regenerateButtons().map(({ disabled }) => disabled)).toEqual([
            false,
            false,
        ]);
    });
    expect(button(/1 step$/u).getAttribute("aria-expanded")).toBe("true");
    expect(clockSpy.mock.calls.filter(([ms]) => ms === FIRST_ASKED_AT)).toEqual(
        [],
    );
    expect(clockSpy).toHaveBeenCalled();
});

it("keeps an IME composition and skips composer renders while a reply streams", async () => {
    const user = userEvent.setup();
    const renders = vi.spyOn(composerModule, "SessionComposer");
    const source = watchNext();
    await renderAnswered();
    await user.type(composer(), "Go{Enter}");
    await push(
        source,
        eventFrame(
            1,
            turnStarted("u-sent", "Go", "a1"),
            stepStarted("a2", "u-sent"),
            thinkingDelta("Plan"),
        ),
    );
    await screen.findByRole("button", { name: /1 step$/u });

    const textarea = composer();
    textarea.focus();
    fireEvent.compositionStart(textarea);
    fireEvent.change(textarea, { target: { value: "ni hao" } });
    expect(renders).toHaveBeenCalled();
    renders.mockClear();
    const pushWhileComposing = async (...frames: SessionFrame[]) => {
        for (const frame of frames) {
            // oxlint-disable-next-line no-await-in-loop -- each frame renders before the next one arrives
            await push(source, frame);
            expect(composer()).toBe(textarea);
            expect(textarea.value).toBe("ni hao");
        }
    };
    await pushWhileComposing(
        eventFrame(4, thinkingDelta(" more")),
        eventFrame(5, thinkingDelta("\nsecond line")),
    );
    expect(renders).not.toHaveBeenCalled();
    await pushWhileComposing(eventFrame(6, textDelta("Hel", 1)));
    await screen.findByText("Replying…");
    renders.mockClear();
    await pushWhileComposing(
        eventFrame(7, textDelta("lo ", 1)),
        eventFrame(8, textDelta("world", 1)),
    );
    await waitFor(() => {
        expect(document.body.textContent).toContain("Hello world");
    });
    expect(renders).not.toHaveBeenCalled();

    const call = { id: "t1", name: "bash", arguments: '{"command":"ls"}' };
    await push(
        source,
        eventFrame(
            9,
            {
                case: "messageSettled",
                value: question("u-sent", "Go", { parentId: "a1" }),
            },
            {
                case: "messageSettled",
                value: answer("a2", "", "u-sent", {
                    blocks: [{ case: "toolCall", value: call }],
                }),
            },
            {
                case: "toolCallStarted",
                value: {
                    blockIndex: 0,
                    callId: call.id,
                    name: call.name,
                    arguments: call.arguments,
                },
            },
        ),
    );
    await screen.findByText("Running shell…");
    renders.mockClear();
    for (const [index, outputDelta] of ["a\n", "b\n", "c\n"].entries()) {
        // oxlint-disable-next-line no-await-in-loop -- each frame renders before the next one arrives
        await push(
            source,
            eventFrame(12 + index, {
                case: "toolCallUpdated",
                value: { callId: call.id, outputDelta },
            }),
        );
    }
    expect(renders).not.toHaveBeenCalled();

    expect(composer()).toBe(textarea);
    expect(document.activeElement).toBe(textarea);
    expect(textarea.value).toBe("ni hao");
    fireEvent.keyDown(textarea, { key: "Enter" });
    expect(rpc.sendInput).toHaveBeenCalledOnce();

    fireEvent.compositionEnd(textarea);
    fireEvent.change(textarea, { target: { value: "你好" } });
    fireEvent.keyDown(textarea, { key: "Enter" });
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalledTimes(2);
    });
    expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
        content: "你好",
        delivery: "followUp",
    });
});

it("inspects ordered timeline steps and markdown code blocks in the right pane", async () => {
    const user = userEvent.setup();
    rpc.listMessages.mockResolvedValue(
        history(
            [
                question("u1", "Explain code"),
                answer("a1", "", "u1", {
                    blocks: [
                        {
                            case: "thinking",
                            value: {
                                thinking: "Checking files",
                                startedAt: 1000,
                                finishedAt: 2200,
                            },
                        },
                        toolCall("tc1", "read_file", { path: "src/app.ts" }),
                        toolCall("tc2", "bash", { command: "npm test" }),
                        toolCall("tc3", "web_search", { query: "lemma" }),
                    ],
                }),
                toolResultOf(
                    "t1",
                    "a1",
                    "const x = 1;",
                    {
                        toolCallId: "tc1",
                        toolName: "read_file",
                        isError: false,
                    },
                    { path: "src/app.ts" },
                ),
                toolResultOf(
                    "t2",
                    "t1",
                    "boom",
                    { toolCallId: "tc2", toolName: "bash", isError: true },
                    { stderr: "boom", exit_code: 1 },
                ),
                toolResultOf(
                    "t3",
                    "t2",
                    "1. Lemma Docs",
                    {
                        toolCallId: "tc3",
                        toolName: "web_search",
                        isError: false,
                    },
                    {
                        provider: "brave",
                        results: [
                            {
                                title: "Lemma Docs",
                                url: "https://lemma.example",
                                snippet: "Docs summary",
                            },
                        ],
                    },
                ),
                answer(
                    "a2",
                    "Here it is:\n\n```ts\nconst answer = 42;\n```\n",
                    "t3",
                ),
            ],
            "a2",
        ),
    );

    render(viewOf());
    await user.click(
        await screen.findByRole("button", { name: /Thought 1\.2s/u }),
    );
    await user.click(button(/Checking files/u));
    expect(
        await screen.findByRole("heading", { level: 2, name: "Thought" }),
    ).toBeDefined();

    await user.click(button(/src\/app\.ts/u));
    expect(
        await screen.findByRole("heading", { level: 2, name: "src/app.ts" }),
    ).toBeDefined();
    expect(
        document.querySelector(
            '[data-slot="code-block"] [data-streamdown="code-block-body"]',
        )?.textContent,
    ).toBe("const x = 1;");

    await user.click(button(/^Shell\s*npm test/u));
    expect(screen.getAllByText("Failed · Fixed later")).toHaveLength(2);
    expect(screen.getByText(/boom/u)).toBeDefined();

    await user.click(button(/^Search\s*lemma/u));
    expect(screen.getByRole("link", { name: /Lemma Docs/u })).toBeDefined();
    expect(button(/^Search\s*lemma/u).dataset.active).toBe("");

    await user.click(button("Close"));
    expect(screen.queryByRole("heading", { level: 2 })).toBeNull();

    await user.click(button("Open on right"));
    expect(
        await screen.findByRole("heading", { level: 2, name: "ts" }),
    ).toBeDefined();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("heading", { level: 2, name: "ts" })).toBeNull();
});

it("toggles the tree with Ctrl+K, switches branches, rewinds, restores, and reports a failed label", async () => {
    const user = userEvent.setup();
    rpc.listMessages.mockResolvedValue(
        history(
            [
                question("u1", "First question"),
                answer("a1", "First reply", "u1"),
                answer("a1b", "Alt reply", "u1"),
            ],
            "a1",
        ),
    );
    render(viewOf());
    expect(await screen.findByText("First reply")).toBeDefined();

    fireEvent.keyDown(window, { key: "k", ctrlKey: true, altKey: true });
    fireEvent.keyDown(composer(), { key: "k", ctrlKey: true, bubbles: true });
    expect(treePane()).toBeNull();
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(treePane()).not.toBeNull();
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(treePane()).toBeNull();

    await user.click(button("Tree · 2 paths"));
    await user.click(button(/Alt reply/u));
    await waitFor(() => {
        expect(rpc.setSessionLeaf).toHaveBeenCalledWith({
            sessionId: "c1",
            leafId: "a1b",
        });
    });
    await waitFor(() => {
        expect(
            within(screen.getByRole("tree"))
                .getByRole("treeitem", { name: /Alt reply/u })
                .getAttribute("aria-selected"),
        ).toBe("true");
    });

    rpc.setMessageLabel.mockRejectedValueOnce(rpcFailure("internal"));
    await user.click(screen.getAllByRole("button", { name: "Add label" })[0]!);
    await user.type(
        screen.getByRole("textbox", { name: "Label" }),
        "important{Enter}",
    );
    expect(await screen.findByText("Internal error")).toBeDefined();

    await user.click(
        within(screen.getByRole("tree")).getByRole("button", {
            name: /First question/u,
        }),
    );
    expect(treePane()).toBeNull();
    expect(composer().value).toBe("First question");
    expect(document.activeElement).toBe(composer());
    await user.click(button("Restore branch"));
    expect(composer().value).toBe("");

    await user.type(composer(), "Next{Enter}");
    await user.click(button("Tree · 2 paths"));
    await user.click(
        within(screen.getByRole("tree")).getByRole("button", {
            name: /First question/u,
        }),
    );
    expect(treePane()).not.toBeNull();
    expect(composer().value).toBe("");
});

it("takes no edits while a branch switch is on its way", async () => {
    const user = userEvent.setup();
    const switching = Promise.withResolvers<Session>();
    rpc.setSessionLeaf.mockReturnValueOnce(switching.promise);
    rpc.listMessages.mockResolvedValue(
        history(
            [
                question("u1", "First question"),
                answer("a1", "First reply", "u1"),
                answer("a1b", "Alt reply", "u1"),
            ],
            "a1",
        ),
    );
    render(viewOf());
    await screen.findByText("First reply");
    await user.click(button("Tree · 2 paths"));

    await user.click(button(/Alt reply/u));

    expect(regenerateButtons()[0]?.disabled).toBe(true);
    expect(directoryAccess()).toBe("readonly");
    expect(composer().disabled).toBe(false);
    await user.click(button(/First question/u));
    expect(composer().value).toBe("");
    expect(rpc.setSessionLeaf).toHaveBeenCalledOnce();

    await act(async () => {
        switching.resolve(wireSession({ id: "c1", leafId: "a1b" }));
        await switching.promise;
    });
    await waitFor(() => {
        expect(directoryAccess()).toBe("editable");
    });
    expect(regenerateButtons()[0]?.disabled).toBe(false);
});

it("says why a label written before another client took over is not saved", async () => {
    const user = userEvent.setup();
    await renderAnswered();
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    await user.click(screen.getAllByRole("button", { name: "Add label" })[0]!);
    const field = screen.getByRole("textbox", { name: "Label" });
    await user.type(field, "important");

    await listRow({ leafId: "a1" });
    expect(screen.queryByRole("button", { name: "Add label" })).toBeNull();
    await user.type(field, "{Enter}");

    expect(
        await screen.findByText(
            "Another window controls this session. Take over to make changes.",
        ),
    ).toBeDefined();
    expect(rpc.setMessageLabel).not.toHaveBeenCalled();
    expect(screen.queryByRole("textbox", { name: "Label" })).toBeNull();
});

it("retries a failed turn with the selected model and offers no retry without one", async () => {
    const user = userEvent.setup();
    rpc.listMessages.mockResolvedValue(
        history(
            [
                question("u0", "First"),
                answer("a0", "Done", "u0"),
                question("u1", "Run task", { parentId: "a0" }),
                failed("a1", "u1", { reason: "provider_failure", detail: "" }),
            ],
            "a1",
        ),
    );

    const { rerender } = render(viewOf({ providers: ready([]) }));
    await screen.findByText(
        "The provider failed or is overloaded. Try again or switch models.",
    );
    expect(screen.queryByRole("button", { name: /^Retry/u })).toBeNull();
    expect(screen.queryByRole("button", { name: "Regenerate" })).toBeNull();
    expect(button("Switch model")).toBeDefined();

    rerender(viewOf());
    await user.click(button("Switch model"));
    expect(
        await screen.findByRole("combobox", { name: "Search models…" }),
    ).toBeDefined();
    await user.keyboard("{Escape}");

    rpc.sendInput.mockRejectedValueOnce(rpcFailure("internal"));
    await user.click(button("Retry with m1"));
    expect(await screen.findByText("Internal error")).toBeDefined();
    await user.click(await screen.findByRole("button", { name: /^Retry/u }));

    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalledTimes(2);
    });
    expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
        sessionId: "c1",
        content: "Run task",
        endpointId: "p1:openai-chat-completions",
        model: "m1",
        delivery: "start",
        branch: { case: "message", value: "a0" },
    });
});

it("stores the selected model for its session and keeps it over the model of the latest reply", async () => {
    const user = userEvent.setup();
    const providers = ready([
        wireProvider({
            id: "p1",
            models: ["m1", "m2", "m3"].map((id) =>
                wireModel({ id, name: id.toUpperCase() }),
            ),
        }),
    ]);
    rpc.getSessionSettings.mockResolvedValue({
        model: { endpointId: "p1:openai-chat-completions", model: "m3" },
        params: {},
    });
    await renderAnswered({ providers });

    await user.click(await screen.findByRole("button", { name: "M3" }));
    await user.click(await screen.findByRole("option", { name: /M2/u }));

    expect(button("M2")).toBeDefined();
    await waitFor(() => {
        expect(rpc.setSessionSettings).toHaveBeenLastCalledWith({
            sessionId: "c1",
            settings: {
                model: {
                    endpointId: "p1:openai-chat-completions",
                    model: "m2",
                },
                params: {},
            },
        });
    });
});

it("shows a failure line under every failed reply and offers the actions of the last one", async () => {
    const user = userEvent.setup();
    const onOpenProvider = vi.fn<(providerId: string) => void>();
    rpc.listMessages.mockResolvedValue(
        history(
            [
                question("u0", "First"),
                failed("a0", "u0", { reason: "context_limit", detail: "" }),
                question("u1", "Second", { parentId: "a0" }),
                failed("a1", "u1", {
                    reason: "api_key_invalid",
                    detail: "upstream 401",
                }),
            ],
            "a1",
        ),
    );

    render(viewOf({ onOpenProvider }));

    expect(
        await screen.findByText(
            "The session exceeds the model's context window. Start a new session or switch models.",
        ),
    ).toBeDefined();
    expect(
        screen.getByText(
            "The API key is invalid. Update it in the provider settings.",
        ),
    ).toBeDefined();
    expect(screen.queryByRole("button", { name: "New session" })).toBeNull();
    await user.click(button("Show details"));
    expect(screen.getByText("upstream 401")).toBeDefined();

    await user.click(button("Open provider settings"));
    expect(onOpenProvider).toHaveBeenCalledExactlyOnceWith("p1");
});

it("offers no actions for a failed turn whose failure maps to none", async () => {
    rpc.listMessages.mockResolvedValue(
        history(
            [
                question("u1", "Hello"),
                failed("a1", "u1", { reason: "internal", detail: "" }),
            ],
            "a1",
        ),
    );

    render(viewOf());

    expect(await screen.findByText("Internal error")).toBeDefined();
    expect(screen.queryByRole("button", { name: /^Retry/u })).toBeNull();
    expect(screen.queryByRole("button", { name: "Switch model" })).toBeNull();
});

it("shows the queue of a run, steers it, reports a failed stop, and notes a broken watch", async () => {
    const user = userEvent.setup();
    const source = watchNext();
    await renderAnswered();
    await user.type(composer(), "Run it{Enter}");
    await push(
        source,
        eventFrame(1, turnStarted("u-sent", "Run it", "a1"), {
            case: "queueUpdated",
            value: [
                {
                    messageId: "q1",
                    content: "queued",
                    endpointId: "p1:openai-chat-completions",
                    model: "m1",
                    delivery: "followUp",
                },
            ],
        }),
    );
    expect(await screen.findByText("1 queued")).toBeDefined();

    await user.type(composer(), "interrupt now");
    await user.click(button("Steer"));
    await waitFor(() => {
        expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
            content: "interrupt now",
            delivery: "steer",
        });
    });
    expect(composer().value).toBe("");

    rpc.abortSession.mockRejectedValueOnce(rpcFailure("internal"));
    await user.click(button("Stop"));
    expect(await screen.findByText("Internal error")).toBeDefined();

    source.fail(new RpcError(ENGINE_DISCONNECTED));
    expect(await screen.findAllByText("Reconnecting…")).toHaveLength(2);
});

it("isolates unsent drafts per session, trims on send, and closes the pane across switches", async () => {
    const user = userEvent.setup();
    rpc.getDraft
        .mockResolvedValueOnce("")
        .mockResolvedValueOnce("")
        .mockResolvedValueOnce("  draft for c1  ");
    const { rerender } = render(viewOf());
    await composerReady();
    await user.type(composer(), "  draft for c1  ");
    await user.click(button(/^Tree/u));
    expect(screen.getByRole("tree")).toBeDefined();

    rerender(viewOf({ sessionId: "c2" }));
    await waitFor(() => {
        expect(rpc.listMessages).toHaveBeenCalledWith({ sessionId: "c2" });
    });
    expect(screen.queryByRole("tree")).toBeNull();
    expect(composer().value).toBe("");
    await composerReady();
    await user.type(composer(), "draft for c2");

    rerender(viewOf());
    expect(composer().value).toBe("  draft for c1  ");
    await composerReady();
    await user.click(button("Send"));
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalledOnce();
    });
    expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
        sessionId: "c1",
        content: "draft for c1",
    });
    expect(composer().value).toBe("");
});

it("regenerates any answered turn beside its first answer", async () => {
    const user = userEvent.setup();
    rpc.listMessages.mockResolvedValue(
        history(
            [
                question("u1", "First"),
                answer("a1", "Reply 1", "u1"),
                question("u2", "Second", { parentId: "a1" }),
                answer("a2", "Reply 2", "u2"),
            ],
            "a2",
        ),
    );
    render(viewOf());
    await screen.findByText("Reply 2");

    await user.click(regenerateButtons()[0]!);

    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalledOnce();
    });
    expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
        content: "First",
        endpointId: "p1:openai-chat-completions",
        model: "m1",
        branch: { case: "root" },
    });
});

it("opens the advanced parameter pane from the plus menu and sends switched-on TurnParams", async () => {
    const user = userEvent.setup();
    await renderAnswered();
    await user.click(button("More options"));
    await user.click(
        await screen.findByRole("menuitemcheckbox", {
            name: "Request parameters",
        }),
    );

    await user.click(
        await screen.findByRole("switch", { name: "Temperature" }),
    );
    await user.type(composer(), "warm{Enter}");
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalledOnce();
    });
    expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
        content: "warm",
        webSearchMode: "tool",
        params: {
            case: "explicit",
            value: { temperature: { case: "float", value: 0 } },
        },
    });
});

it("mirrors the draft of another client, stops its run, and focuses the composer once a click took over", async () => {
    const user = userEvent.setup();
    const messages = [question("u1", "First"), answer("a1", "Reply 1", "u1")];
    rpc.listMessages.mockResolvedValue(
        wireMessages({
            messages,
            leafId: "a1",
            control: "elsewhere",
            draft: "half a",
        }),
    );
    render(viewOf());
    await screen.findByText("Reply 1");
    const isLocked = () => composer().closest("[inert]") !== null;
    expect(composer().value).toBe("half a");
    expect(isLocked()).toBe(true);
    expect(regenerateButtons()[0]?.disabled).toBe(true);
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(screen.queryByRole("button", { name: "Add label" })).toBeNull();
    await user.click(
        within(screen.getByRole("tree")).getByRole("button", {
            name: /First/u,
        }),
    );
    expect(treePane()).not.toBeNull();

    await listRow({ leafId: "a1", draft: "half a thought" });
    expect(composer().value).toBe("half a thought");

    rpc.listMessages.mockResolvedValue(
        wireMessages({
            messages: [
                ...messages,
                question("u2", "half a thought", { parentId: "a1" }),
            ],
            leafId: "u2",
            activeMessageId: "u2",
            control: "elsewhere",
        }),
    );
    await listRow({ leafId: "u2", activeMessageId: "u2" });
    expect(composer().value).toBe("");
    await user.click(await screen.findByRole("button", { name: "Stop" }));
    expect(rpc.abortSession).toHaveBeenCalledOnce();

    const taking = Promise.withResolvers<Session>();
    rpc.takeControl.mockReturnValueOnce(taking.promise);
    await user.click(button("Take over"));
    expect(button("Taking over…").getAttribute("aria-busy")).toBe("true");
    expect(isLocked()).toBe(true);
    await act(async () => {
        taking.resolve(
            wireSession({ id: "c1", leafId: "u2", activeMessageId: "u2" }),
        );
        await taking.promise;
    });
    await waitFor(() => {
        expect(isLocked()).toBe(false);
    });
    expect(document.activeElement).toBe(composer());
    expect(screen.queryByRole("button", { name: "Taking over…" })).toBeNull();
    expect(rpc.setDraft).not.toHaveBeenCalled();
});

it("fills the context window with the active path and totals the whole session", async () => {
    const user = userEvent.setup();
    rpc.listMessages.mockResolvedValue(
        history(
            [
                question("u1", "First"),
                answer("a1", "Reply 1", "u1", {
                    usage: { input: 12_400, output: 300, cache_read: 8000 },
                }),
                answer("a1b", "Reply 2", "u1", {
                    usage: { input: 600, output: 40 },
                }),
            ],
            "a1",
        ),
    );
    const { rerender } = render(viewOf());

    await user.click(
        await screen.findByRole("button", { name: "12.4k / 128k context" }),
    );
    expect(await screen.findByText("Token usage")).toBeDefined();
    expect(
        screen
            .getAllByRole("term")
            .map((term) => [
                term.textContent,
                term.nextElementSibling?.textContent,
            ]),
    ).toEqual([
        ["Input", "13,000"],
        ["Cache read", "8,000"],
        ["Output", "340"],
    ]);

    const windowless = wireProvider({
        id: "p1",
        models: [wireModelWithoutWindow({ id: "m1" })],
    });
    for (const providers of [[windowless], []]) {
        rerender(viewOf({ providers: ready(providers) }));
        expect(button("13k in · 340 out")).toBeDefined();
        expect(screen.queryByRole("button", { name: /context/u })).toBeNull();
    }
});

it("shows no token usage while no reply reported any", async () => {
    await renderAnswered();

    expect(screen.queryByRole("button", { name: /context|in ·/u })).toBeNull();
});

const directoryAccess = () =>
    screen.getByRole("status", { name: "Directory access" }).textContent;

it("passes editable directory state only while the session is idle and controlled here", async () => {
    const user = userEvent.setup();
    const source = watchNext();
    await renderAnswered();

    expect(directoryAccess()).toBe("editable");

    await user.type(composer(), "Go{Enter}");
    await push(source, eventFrame(1, turnStarted("u-sent", "Go", "a1")));
    expect(directoryAccess()).toBe("readonly");

    await push(
        source,
        eventFrame(
            2,
            ...turnDone(
                question("u-sent", "Go", { parentId: "a1" }),
                answer("a2", "Done", "u-sent"),
            ),
        ),
    );
    await waitFor(() => {
        expect(directoryAccess()).toBe("editable");
    });

    await listRow({ leafId: "a2", control: "elsewhere" });
    await waitFor(() => {
        expect(directoryAccess()).toBe("readonly");
    });
});

it("keeps the turns, the draft, and the dock while the providers cannot be loaded", async () => {
    const user = userEvent.setup();
    const onRetryProviders = vi.fn<() => void>();
    rpc.getDraft.mockResolvedValue("half typed");
    rpc.listMessages.mockResolvedValue(
        history(
            [
                question("u1", "First"),
                failed("a1", "u1", { reason: "api_key_invalid", detail: "" }),
            ],
            "a1",
        ),
    );
    const providers = loadFailed(new RpcError(ENGINE_DISCONNECTED));

    const { rerender } = render(viewOf({ providers, onRetryProviders }));

    await screen.findByRole("button", { name: "Open provider settings" });
    expect(screen.getByText("First")).toBeDefined();
    expect(composer().value).toBe("half typed");
    expect(composer().disabled).toBe(true);
    expect(button("Select model")).toHaveProperty("disabled", true);
    expect(screen.queryByRole("button", { name: "Switch model" })).toBeNull();
    await user.click(button("Retry"));
    expect(onRetryProviders).toHaveBeenCalledOnce();

    rerender(viewOf({ providers: LOADING, onRetryProviders }));
    expect(button("Loading…")).toHaveProperty("disabled", true);
    expect(composer().disabled).toBe(true);

    rerender(viewOf({ onRetryProviders }));
    expect(composer().disabled).toBe(false);
    expect(composer().value).toBe("half typed");
});
