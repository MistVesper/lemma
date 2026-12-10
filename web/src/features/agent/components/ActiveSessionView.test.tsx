import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";
import { Code, ConnectError } from "@connectrpc/connect";
import { toast, Toaster, TooltipProvider } from "@lemma/ui";
import {
    act,
    fireEvent,
    render,
    screen,
    waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import type { ModelProviderGroup } from "@/features/provider";
import {
    InputDelivery,
    InputDisposition,
    RequestOptionsSchema,
    SessionEventSchema,
    WebSearchMode,
} from "@/gen/lemma/v1/agent_pb";
import { OpenaiChatFeaturesSchema } from "@/gen/lemma/v1/openai_chat_pb";
import {
    ListMessagesResponseSchema,
    MessageStatus,
    SetMessageLabelResponseSchema,
} from "@/gen/lemma/v1/session_pb";
import type {
    ListMessagesResponse,
    MessageSchema,
} from "@/gen/lemma/v1/session_pb";

import { useActiveSessionStore } from "../store";
import type { TurnTarget } from "../turn-target";
import type { ModelSelection } from "../useModelSelection";
import { ActiveSessionView } from "./ActiveSessionView";
import type { ActiveSessionViewProps } from "./ActiveSessionView";

type MessageInit = MessageInitShape<typeof MessageSchema>;

type MessageExtra = Omit<
    Extract<MessageInit, { $typeName?: never }>,
    "$typeName"
>;

type Stream = AsyncIterable<{ event?: unknown }>;

const firstButton = (name: string): HTMLElement => {
    const [button] = screen.getAllByRole("button", { name });
    if (button === undefined) {
        throw new TypeError(`missing ${name} button`);
    }
    return button;
};

const rpc = vi.hoisted(() => ({
    listMessages:
        vi.fn<(req: { sessionId: string }) => Promise<ListMessagesResponse>>(),
    setSessionLeaf:
        vi.fn<
            (req: { sessionId: string; leafId?: string }) => Promise<unknown>
        >(),
    setMessageLabel:
        vi.fn<
            (req: {
                sessionId: string;
                messageId: string;
                label: string;
            }) => Promise<unknown>
        >(),
    sendInput:
        vi.fn<
            (req: {
                sessionId: string;
                content: string;
                providerId: string;
                model: string;
                delivery: InputDelivery;
                parentId?: string;
            }) => Promise<{ messageId: string; disposition: InputDisposition }>
        >(),
    watchSession:
        vi.fn<(req: { sessionId: string; afterSeq: bigint }) => Stream>(),
    abortSession: vi.fn<(req: { sessionId: string }) => Promise<unknown>>(),
}));

vi.mock("@/rpc/clients", () => ({
    agentClient: {
        sendInput: rpc.sendInput,
        watchSession: rpc.watchSession,
        abortSession: rpc.abortSession,
    },
    sessionClient: {
        listMessages: rpc.listMessages,
        setSessionLeaf: rpc.setSessionLeaf,
        setMessageLabel: rpc.setMessageLabel,
    },
}));

const defaultOptions: ModelSelection[] = [{ providerId: "p1", model: "m1" }];

const defaultProviders: ModelProviderGroup[] = [
    {
        id: "p1",
        name: "Acme",
        enabled: true,
        models: [
            {
                id: "m1",
                name: "m1",
                features: {
                    case: "openaiChat",
                    value: create(OpenaiChatFeaturesSchema, { tools: true }),
                },
            },
        ],
    },
];

const protoMessage = (
    id: string,
    role: string,
    content: string,
    extra: MessageExtra = {},
): MessageInit => ({
    id,
    role,
    blocks:
        content === ""
            ? []
            : [{ kind: { case: "text", value: { text: content } } }],
    status: MessageStatus.DONE,
    providerId: role === "assistant" ? "p1" : "",
    model: role === "assistant" ? "m1" : "",
    createdAt: timestampFromDate(new Date(2026, 9, 31, 9, 5)),
    ...extra,
});

const history = (messages: MessageInit[], leafId = ""): ListMessagesResponse =>
    create(ListMessagesResponseSchema, { messages, leafId });

const doneStream = async function* () {
    await Promise.resolve();
    yield {
        event: create(SessionEventSchema, {
            seq: 1n,
            kind: { case: "turnDone", value: {} },
        }),
    };
};

const renderActive = (props: Partial<ActiveSessionViewProps> = {}) =>
    render(
        <TooltipProvider>
            <Toaster />
            <ActiveSessionView
                sessionId="c1"
                directory="/work/alpha"
                modelOptions={defaultOptions}
                providers={defaultProviders}
                onOpenProviders={vi.fn<() => void>()}
                {...props}
            />
        </TooltipProvider>,
    );

const composer = () => screen.getByRole("textbox", { name: "Type a message…" });

beforeEach(() => {
    useActiveSessionStore.getState().reset();
    localStorage.clear();
    vi.resetAllMocks();
    toast.dismiss();
    rpc.listMessages.mockResolvedValue(history([]));
    rpc.sendInput.mockResolvedValue({
        messageId: "u-sent",
        disposition: InputDisposition.STARTED,
    });
    rpc.watchSession.mockImplementation(doneStream);
    rpc.abortSession.mockResolvedValue({});
    rpc.setSessionLeaf.mockResolvedValue({});
    rpc.setMessageLabel.mockImplementation(({ label }) =>
        Promise.resolve(
            create(SetMessageLabelResponseSchema, {
                message: protoMessage("u1", "user", "q", { label }),
            }),
        ),
    );
});

it("inspects ordered timeline steps and markdown code blocks in the right pane", async () => {
    const user = userEvent.setup();
    rpc.listMessages.mockResolvedValue(
        history(
            [
                protoMessage("u1", "user", "Explain code"),
                protoMessage("a1", "assistant", "", {
                    parentId: "u1",
                    blocks: [
                        {
                            kind: {
                                case: "thinking",
                                value: {
                                    thinking: "Checking files",
                                    startedAt: timestampFromDate(
                                        new Date(1000),
                                    ),
                                    finishedAt: timestampFromDate(
                                        new Date(2200),
                                    ),
                                },
                            },
                        },
                        {
                            kind: {
                                case: "toolCall",
                                value: {
                                    id: "tc1",
                                    name: "read_file",
                                    arguments: '{"path":"src/app.ts"}',
                                },
                            },
                        },
                        {
                            kind: {
                                case: "toolCall",
                                value: {
                                    id: "tc2",
                                    name: "bash",
                                    arguments: '{"command":"npm test"}',
                                },
                            },
                        },
                        {
                            kind: {
                                case: "toolCall",
                                value: {
                                    id: "tc3",
                                    name: "web_search",
                                    arguments: '{"query":"lemma"}',
                                },
                            },
                        },
                    ],
                }),
                protoMessage("t1", "tool", "const x = 1;", {
                    parentId: "a1",
                    toolResult: {
                        toolCallId: "tc1",
                        isError: false,
                        details: '{"path":"src/app.ts"}',
                    },
                }),
                protoMessage("t2", "tool", "boom", {
                    parentId: "t1",
                    toolResult: {
                        toolCallId: "tc2",
                        isError: true,
                        details: '{"stderr":"boom","exit_code":1}',
                    },
                }),
                protoMessage("t3", "tool", "1. Lemma Docs", {
                    parentId: "t2",
                    toolResult: {
                        toolCallId: "tc3",
                        isError: false,
                        details: JSON.stringify({
                            provider: "brave",
                            results: [
                                {
                                    title: "Lemma Docs",
                                    url: "https://lemma.example",
                                    snippet: "Docs summary",
                                },
                            ],
                        }),
                    },
                }),
                protoMessage(
                    "a2",
                    "assistant",
                    "Here it is:\n\n```ts\nconst answer = 42;\n```\n",
                    { parentId: "t3" },
                ),
            ],
            "a2",
        ),
    );

    renderActive();
    await user.click(
        await screen.findByRole("button", { name: /Thought 1\.2s/u }),
    );
    await user.click(screen.getByRole("button", { name: /Checking files/u }));
    expect(
        await screen.findByRole("heading", { level: 2, name: "Thought" }),
    ).toBeDefined();

    await user.click(screen.getByRole("button", { name: /src\/app\.ts/u }));
    expect(
        await screen.findByRole("heading", { level: 2, name: "src/app.ts" }),
    ).toBeDefined();
    expect(screen.getByText("const x = 1;")).toBeDefined();

    await user.click(screen.getByRole("button", { name: /^bash\s*npm test/u }));
    expect(screen.getAllByText("Failed · fixed later")).toHaveLength(2);
    expect(screen.getByText(/boom/u)).toBeDefined();

    await user.click(screen.getByRole("button", { name: /lemma/u }));
    expect(screen.getByRole("link", { name: /Lemma Docs/u })).toBeDefined();

    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("heading", { level: 2 })).toBeNull();

    await user.click(
        await screen.findByRole("button", { name: "Open on right" }),
    );
    expect(
        await screen.findByRole("heading", { level: 2, name: "ts" }),
    ).toBeDefined();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("heading", { level: 2, name: "ts" })).toBeNull();
});

it("toggles tree with Ctrl+K, switches branches, rewinds, restores, and labels nodes", async () => {
    const user = userEvent.setup();
    rpc.listMessages.mockResolvedValue(
        history(
            [
                protoMessage("u1", "user", "First question"),
                protoMessage("a1", "assistant", "First reply", {
                    parentId: "u1",
                }),
                protoMessage("a1b", "assistant", "Alt reply", {
                    parentId: "u1",
                }),
            ],
            "a1",
        ),
    );

    renderActive();
    expect(await screen.findByText("First reply")).toBeDefined();

    fireEvent.keyDown(window, { key: "k", ctrlKey: true, altKey: true });
    expect(screen.queryByText("Session tree")).toBeNull();

    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(await screen.findByText("Session tree")).toBeDefined();
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(screen.queryByText("Session tree")).toBeNull();

    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    await user.click(await screen.findByRole("button", { name: /Alt reply/u }));
    await waitFor(() => {
        expect(rpc.setSessionLeaf).toHaveBeenCalledWith({
            sessionId: "c1",
            leafId: "a1b",
        });
    });

    rpc.setMessageLabel.mockRejectedValueOnce(new Error("label failed"));
    await user.click(firstButton("Label"));
    await user.type(
        screen.getByRole("textbox", { name: "Label…" }),
        "important{Enter}",
    );
    expect(
        await screen.findByText("Something went wrong, please try again"),
    ).toBeDefined();

    rpc.setSessionLeaf.mockRejectedValueOnce(new Error("leaf failed"));
    await user.click(screen.getByRole("button", { name: /First reply/u }));
    await waitFor(() => {
        expect(rpc.setSessionLeaf).toHaveBeenCalledTimes(2);
    });

    await user.click(screen.getByRole("button", { name: /First question/u }));
    expect(screen.queryByText("Session tree")).toBeNull();
    expect(composer()).toHaveProperty("value", "First question");

    await user.click(screen.getByRole("button", { name: "Restore branch" }));
    expect(composer()).toHaveProperty("value", "");

    await user.click(screen.getByRole("button", { name: /Tree/u }));
    expect(await screen.findByText("Session tree")).toBeDefined();
    await user.click(screen.getByRole("button", { name: /Tree/u }));
    expect(screen.queryByText("Session tree")).toBeNull();
    await user.click(screen.getByRole("button", { name: /Tree/u }));
    useActiveSessionStore.setState({ streaming: true });
    await user.click(
        await screen.findByRole("button", { name: /First question/u }),
    );
    expect(composer()).toHaveProperty("value", "");
    useActiveSessionStore.setState({ streaming: false });
    await user.click(screen.getByRole("button", { name: "Close" }));
});

it("retries failed turns with or without selected model and handles retry errors", async () => {
    const user = userEvent.setup();
    rpc.listMessages.mockResolvedValue(
        history(
            [
                protoMessage("u0", "user", "First"),
                protoMessage("a0", "assistant", "Done", { parentId: "u0" }),
                protoMessage("u1", "user", "Run task", { parentId: "a0" }),
                protoMessage("a1", "assistant", "", {
                    parentId: "u1",
                    status: MessageStatus.ERROR,
                    error: "Upstream 500",
                    providerId: "p-err",
                    model: "m-err",
                }),
            ],
            "a1",
        ),
    );

    const { rerender } = renderActive({ modelOptions: [], providers: [] });
    expect(await screen.findByText("Upstream 500")).toBeDefined();

    rpc.sendInput.mockRejectedValueOnce(
        new ConnectError("down", Code.Unavailable),
    );
    await user.click(screen.getByRole("button", { name: "Retry with m-err" }));
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalledWith(
            expect.objectContaining({
                sessionId: "c1",
                content: "Run task",
                providerId: "p-err",
                model: "m-err",
                delivery: InputDelivery.START,
                parentId: "a0",
            }),
            expect.anything(),
        );
    });
    expect(
        await screen.findByText("Connection failed, try again"),
    ).toBeDefined();

    rerender(
        <TooltipProvider>
            <Toaster />
            <ActiveSessionView
                sessionId="c1"
                modelOptions={defaultOptions}
                providers={defaultProviders}
                onOpenProviders={vi.fn<() => void>()}
            />
        </TooltipProvider>,
    );

    await user.click(screen.getByRole("button", { name: "Switch model" }));
    expect(
        await screen.findByRole("searchbox", { name: "Search models…" }),
    ).toBeDefined();
    await user.keyboard("{Escape}");

    await user.click(screen.getByRole("button", { name: "Retry with m1" }));
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenLastCalledWith(
            expect.objectContaining({
                providerId: "p1",
                model: "m1",
                parentId: "a0",
            }),
            expect.anything(),
        );
    });

    useActiveSessionStore.setState({
        send: () => Promise.reject(new Error("retry boom")),
    });
    await user.click(screen.getByRole("button", { name: "Retry with m1" }));
    expect(
        await screen.findByText("Something went wrong, please try again"),
    ).toBeDefined();

    await useActiveSessionStore.getState().open("c1");
    rpc.listMessages.mockResolvedValueOnce(
        history(
            [
                protoMessage("u0", "user", "First"),
                protoMessage("a0", "assistant", "", {
                    parentId: "u0",
                    status: MessageStatus.ERROR,
                    error: "Root error",
                    providerId: "p-err",
                    model: "m-err",
                }),
            ],
            "a0",
        ),
    );
    await useActiveSessionStore.getState().open("c2");
    expect(await screen.findByText("Root error")).toBeDefined();
    useActiveSessionStore.setState({
        send: vi.fn<() => Promise<void>>(() => Promise.resolve()),
    });
    await user.click(screen.getByRole("button", { name: "Retry with m1" }));
    expect(useActiveSessionStore.getState().send).toHaveBeenCalledWith(
        expect.objectContaining({ providerId: "p1", model: "m1" }),
        "First",
        "",
    );
});

it("renders streaming step, queued count, steer, follow-up, abort, and reconnect indicators", async () => {
    const user = userEvent.setup();
    renderActive();
    await waitFor(() => {
        expect(rpc.listMessages).toHaveBeenCalled();
    });

    const abort = vi.fn<() => Promise<void>>(() => Promise.resolve());
    const steer = vi.fn<(target: TurnTarget, c: string) => Promise<void>>(() =>
        Promise.resolve(),
    );
    useActiveSessionStore.setState({
        abort,
        steer,
        streaming: true,
        turnStartedAtMs: null,
        currentStep: { kind: "tool", name: "bash" },
        reconnectingOffset: null,
        queuedInputs: [
            {
                messageId: "q1",
                content: "queued",
                providerId: "p1",
                model: "m1",
                delivery: "follow_up",
            },
        ],
    });
    expect(await screen.findByText("Running bash…")).toBeDefined();
    expect(screen.getByText("1 queued")).toBeDefined();

    await user.type(composer(), "interrupt now");
    await user.click(screen.getByRole("button", { name: "Steer" }));
    expect(steer).toHaveBeenCalledWith(
        expect.objectContaining({ providerId: "p1", model: "m1" }),
        "interrupt now",
    );

    await user.click(screen.getByRole("button", { name: "Stop" }));
    expect(abort).toHaveBeenCalledOnce();

    useActiveSessionStore.setState({
        streaming: true,
        turnStartedAtMs: Date.now(),
        currentStep: { kind: "thinking" },
        reconnectingOffset: 12,
        queuedInputs: [],
    });
    expect(
        await screen.findAllByText(
            "Connection interrupted, resuming from event 12…",
        ),
    ).toHaveLength(2);
});

it("isolates unsent drafts per sessionId, trims on send, and closes stale panes across switches", async () => {
    const user = userEvent.setup();
    const { rerender } = renderActive({ sessionId: "c1" });
    await waitFor(() => {
        expect(rpc.listMessages).toHaveBeenCalledWith({ sessionId: "c1" });
    });

    await user.type(composer(), "  draft for c1  ");
    await user.click(screen.getByRole("button", { name: /Tree/u }));
    expect(await screen.findByText("Session tree")).toBeDefined();

    rerender(
        <TooltipProvider>
            <Toaster />
            <ActiveSessionView
                sessionId="c2"
                modelOptions={defaultOptions}
                providers={defaultProviders}
                onOpenProviders={vi.fn<() => void>()}
            />
        </TooltipProvider>,
    );
    await waitFor(() => {
        expect(rpc.listMessages).toHaveBeenCalledWith({ sessionId: "c2" });
    });
    expect(screen.queryByText("Session tree")).toBeNull();
    expect(composer()).toHaveProperty("value", "");

    await user.type(composer(), "draft for c2");
    rerender(
        <TooltipProvider>
            <Toaster />
            <ActiveSessionView
                sessionId="c1"
                modelOptions={defaultOptions}
                providers={defaultProviders}
                onOpenProviders={vi.fn<() => void>()}
            />
        </TooltipProvider>,
    );
    expect(composer()).toHaveProperty("value", "  draft for c1  ");

    await user.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalledWith(
            expect.objectContaining({
                sessionId: "c1",
                content: "draft for c1",
            }),
            expect.anything(),
        );
    });
    expect(composer()).toHaveProperty("value", "");

    useActiveSessionStore.setState({
        send: () => Promise.reject(new Error("submit boom")),
    });
    await user.type(composer(), "trigger error");
    await user.click(screen.getByRole("button", { name: "Send" }));
    expect(
        await screen.findByText("Something went wrong, please try again"),
    ).toBeDefined();
});

it("ignores Ctrl+K inside composer and regenerates settled turns on sibling parentId", async () => {
    const user = userEvent.setup();
    rpc.listMessages.mockResolvedValue(
        history(
            [
                protoMessage("u1", "user", "Explain it"),
                protoMessage("a1", "assistant", "Initial answer", {
                    parentId: "u1",
                }),
            ],
            "a1",
        ),
    );

    const { rerender } = renderActive();
    expect(await screen.findByText("Initial answer")).toBeDefined();

    composer().focus();
    fireEvent.keyDown(composer(), { key: "k", ctrlKey: true, bubbles: true });
    expect(screen.queryByText("Session tree")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Regenerate" }));
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenLastCalledWith(
            expect.objectContaining({
                sessionId: "c1",
                content: "Explain it",
                providerId: "p1",
                model: "m1",
                parentId: "",
            }),
            expect.anything(),
        );
    });
    await waitFor(() => {
        expect(useActiveSessionStore.getState().streaming).toBe(false);
    });

    rerender(
        <TooltipProvider>
            <Toaster />
            <ActiveSessionView
                sessionId="c1"
                modelOptions={[]}
                providers={[]}
                onOpenProviders={vi.fn<() => void>()}
            />
        </TooltipProvider>,
    );
    act(() => {
        useActiveSessionStore.setState({
            items: [
                {
                    id: "u-no-m",
                    role: "user",
                    blocks: [],
                    content: "No model",
                    thinking: "",
                    status: "done",
                    providerId: "",
                    model: "",
                    toolCalls: [],
                },
                {
                    id: "a-no-m",
                    parentId: "u-no-m",
                    role: "assistant",
                    blocks: [],
                    content: "Settled without model",
                    thinking: "",
                    status: "done",
                    providerId: "",
                    model: "",
                    toolCalls: [],
                },
                {
                    id: "u-saved",
                    parentId: "a-no-m",
                    role: "user",
                    blocks: [],
                    content: "Saved model turn",
                    thinking: "",
                    status: "done",
                    providerId: "",
                    model: "",
                    toolCalls: [],
                },
                {
                    id: "a-saved",
                    parentId: "u-saved",
                    role: "assistant",
                    blocks: [],
                    content: "Settled with saved model",
                    thinking: "",
                    status: "done",
                    providerId: "p-saved",
                    model: "m-saved",
                    toolCalls: [],
                },
            ],
        });
    });
    const regenButtons = screen.getAllByRole("button", { name: "Regenerate" });
    await user.click(regenButtons[0]!);
    await user.click(regenButtons[1]!);
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenLastCalledWith(
            expect.objectContaining({
                providerId: "p-saved",
                model: "m-saved",
                parentId: "a-no-m",
            }),
            expect.anything(),
        );
    });
});

it("opens the advanced parameter pane from the plus menu and sends what it switches on", async () => {
    const user = userEvent.setup();
    renderActive({
        providers: [
            {
                id: "p1",
                name: "Acme",
                enabled: true,
                models: [
                    {
                        id: "m1",
                        name: "m1",
                        features: {
                            case: "openaiChat",
                            value: create(OpenaiChatFeaturesSchema, {
                                tools: true,
                                temperature: { min: 0, max: 2 },
                            }),
                        },
                    },
                ],
            },
        ],
    });
    await waitFor(() => {
        expect(rpc.listMessages).toHaveBeenCalled();
    });
    const toggleParams = async () => {
        await user.click(screen.getByRole("button", { name: "More options" }));
        await user.click(
            await screen.findByRole("menuitemcheckbox", {
                name: "Advanced parameters",
            }),
        );
    };

    await toggleParams();
    await user.click(
        await screen.findByRole("switch", { name: "Temperature" }),
    );
    await user.type(composer(), "warm{Enter}");
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalledWith(
            expect.objectContaining({
                content: "warm",
                webSearchMode: WebSearchMode.TOOL,
                options: create(RequestOptionsSchema, {
                    format: { case: "openaiChat", value: { temperature: 1 } },
                }),
            }),
            expect.anything(),
        );
    });
    await toggleParams();

    expect(screen.queryByRole("switch", { name: "Temperature" })).toBeNull();
});
