import { create } from "@bufbuild/protobuf";
import type { MessageInitShape } from "@bufbuild/protobuf";
import { timestampFromDate } from "@bufbuild/protobuf/wkt";
import { Code, ConnectError } from "@connectrpc/connect";
import {
    act,
    fireEvent,
    render,
    screen,
    waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { ModelProviderGroup } from "@/features/provider";
import { stopSessionStatusWatch } from "@/features/session";
import {
    InputDelivery,
    InputDisposition,
    ParamValueSchema,
    QueuedInputSchema,
    RequestParamsSchema,
    SessionEventSchema,
    WatchSessionResponseSchema,
    WebSearchMode,
} from "@/gen/lemma/v1/agent_pb";
import type { WatchSessionResponse } from "@/gen/lemma/v1/agent_pb";
import {
    FailureSchema,
    InvalidArgument_Reason,
    Unauthenticated_Reason,
    Unavailable_Reason,
} from "@/gen/lemma/v1/errors_pb";
import {
    ApiFormat,
    ModelCapabilitiesSchema,
    ModelSchema,
    ParamCatalogItemSchema,
    ParamSpecSchema,
    ParamSurface,
} from "@/gen/lemma/v1/provider_pb";
import type { ParamCatalogItem } from "@/gen/lemma/v1/provider_pb";
import {
    ListMessagesResponseSchema,
    MessageRole,
    MessageSchema,
    MessageStatus,
    SetMessageLabelResponseSchema,
} from "@/gen/lemma/v1/session_pb";
import type { ListMessagesResponse } from "@/gen/lemma/v1/session_pb";
import * as ui from "@/ui";
import { toast, Toaster, TooltipProvider } from "@/ui";

import { openLive } from "../live-state";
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

type Stream = AsyncIterable<WatchSessionResponse>;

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
            (
                req: object,
            ) => Promise<{ messageId: string; disposition: InputDisposition }>
        >(),
    watchSession:
        vi.fn<
            (req: {
                sessionId: string;
                afterSeq: bigint;
                epoch: bigint;
            }) => Stream
        >(),
    abortSession: vi.fn<(req: { sessionId: string }) => Promise<unknown>>(),
    getDraft:
        vi.fn<(req: { sessionId?: string }) => Promise<{ text: string }>>(),
    setDraft:
        vi.fn<
            (req: { sessionId?: string; text: string }) => Promise<unknown>
        >(),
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
        getDraft: rpc.getDraft,
        setDraft: rpc.setDraft,
    },
}));

const defaultOptions: ModelSelection[] = [{ providerId: "p1", model: "m1" }];

const defaultProviders: ModelProviderGroup[] = [
    {
        id: "p1",
        name: "Acme",
        enabled: true,
        apiFormat: ApiFormat.OPENAI,
        models: [
            create(ModelSchema, {
                id: "m1",
                name: "m1",
                enabled: true,
                capabilities: create(ModelCapabilitiesSchema, { tools: true }),
            }),
        ],
    },
];

const defaultCatalog: ParamCatalogItem[] = [
    create(ParamCatalogItemSchema, {
        apiFormat: ApiFormat.OPENAI,
        wire: "temperature",
        surface: ParamSurface.PARAMS,
        step: 0.1,
        template: create(ParamSpecSchema, {
            key: "temperature",
            domain: { case: "floatRange", value: { min: 0, max: 2 } },
        }),
    }),
];

const protoRole = (role: "user" | "assistant" | "tool"): MessageRole =>
    role === "user"
        ? MessageRole.USER
        : role === "tool"
          ? MessageRole.TOOL
          : MessageRole.ASSISTANT;

const protoMessage = (
    id: string,
    role: "user" | "assistant" | "tool",
    content: string,
    extra: MessageExtra = {},
): MessageInit => ({
    id,
    role: protoRole(role),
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

const providerFailure = (detail: string) =>
    create(FailureSchema, {
        kind: {
            case: "unavailable",
            value: { reason: Unavailable_Reason.PROVIDER_FAILURE },
        },
        detail,
    });

const deltaFrame = (seq: bigint, content: string): WatchSessionResponse =>
    create(WatchSessionResponseSchema, {
        epoch: 1n,
        events: [
            create(SessionEventSchema, {
                seq,
                kind: {
                    case: "blockDelta",
                    value: {
                        blockIndex: 0,
                        part: { case: "text", value: { content } },
                    },
                },
            }),
        ],
    });

const createGatedDeltaStream = (
    liveMs: number,
    gate0: Promise<undefined>,
    gate1: Promise<undefined>,
    gate2: Promise<undefined>,
    finishGate: Promise<undefined>,
) =>
    async function* () {
        yield create(WatchSessionResponseSchema, {
            epoch: 1n,
            events: [
                create(SessionEventSchema, {
                    seq: 1n,
                    occurredAt: timestampFromDate(new Date(liveMs)),
                    kind: {
                        case: "turnStarted",
                        value: {
                            messageId: "u-live",
                            parentId: "a2",
                            content: "Live question",
                            providerId: "p1",
                            model: "m1",
                        },
                    },
                }),
                create(SessionEventSchema, {
                    seq: 2n,
                    kind: {
                        case: "stepStarted",
                        value: {
                            messageId: "a-live",
                            parentId: "u-live",
                            providerId: "p1",
                            model: "m1",
                        },
                    },
                }),
            ],
        });
        await gate0;
        yield deltaFrame(3n, "chunk-0 ");
        await gate1;
        yield deltaFrame(4n, "chunk-1 ");
        await gate2;
        yield deltaFrame(5n, "chunk-2 ");
        await finishGate;
        yield create(WatchSessionResponseSchema, {
            epoch: 1n,
            events: [
                create(SessionEventSchema, {
                    seq: 10n,
                    kind: { case: "turnDone", value: {} },
                }),
            ],
        });
    };

const countHistoricalCalls = (
    calls: readonly (readonly [number])[],
    targets: ReadonlySet<number>,
): number => calls.filter(([ms]) => targets.has(ms)).length;

const regenerateDisabledStates = () =>
    screen
        .getAllByRole("button", { name: "Regenerate" })
        .map((button) => button.hasAttribute("disabled"));

const doneStream = async function* () {
    await Promise.resolve();
    yield create(WatchSessionResponseSchema, {
        epoch: 1n,
        events: [
            create(SessionEventSchema, {
                seq: 1n,
                kind: { case: "turnDone", value: {} },
            }),
        ],
    });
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
                paramCatalog={defaultCatalog}
                onOpenProviders={vi.fn<() => void>()}
                onOpenProvider={vi.fn<(providerId: string) => void>()}
                onNewSession={vi.fn<() => void>()}
                {...props}
            />
        </TooltipProvider>,
    );

const composer = () => screen.getByRole("textbox", { name: "Type a message…" });

beforeEach(() => {
    stopSessionStatusWatch();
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
    rpc.getDraft.mockResolvedValue({ text: "" });
    rpc.setDraft.mockResolvedValue({});
    rpc.setMessageLabel.mockImplementation(({ label }) =>
        Promise.resolve(
            create(SetMessageLabelResponseSchema, {
                message: protoMessage("u1", "user", "q", { label }),
            }),
        ),
    );
});

afterEach(() => {
    vi.restoreAllMocks();
});

it("renders loading skeleton and retryable error state when listMessages fails", async () => {
    const user = userEvent.setup();
    rpc.listMessages
        .mockRejectedValueOnce(new ConnectError("down", Code.Unavailable))
        .mockResolvedValueOnce(
            history([protoMessage("u1", "user", "Recovered turn")], "u1"),
        );

    renderActive();

    expect(screen.getByRole("status", { name: "Loading…" })).toBeDefined();
    expect(
        await screen.findByText("Connection failed, try again"),
    ).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByText("Recovered turn")).toBeDefined();
});

it("keeps settled historical TurnView instances from re-rendering while a live turn starts, streams, and ends", async () => {
    const HIST_1_MS = 1_700_000_001_000;
    const HIST_2_MS = 1_700_000_002_000;
    const LIVE_MS = 1_700_000_099_000;

    rpc.listMessages.mockResolvedValue(
        history(
            [
                protoMessage("u1", "user", "Historical Q1", {
                    createdAt: timestampFromDate(new Date(HIST_1_MS)),
                }),
                protoMessage("a1", "assistant", "Historical A1", {
                    parentId: "u1",
                }),
                protoMessage("u2", "user", "Historical Q2", {
                    parentId: "a1",
                    createdAt: timestampFromDate(new Date(HIST_2_MS)),
                }),
                protoMessage("a2", "assistant", "Historical A2", {
                    parentId: "u2",
                }),
            ],
            "a2",
        ),
    );

    const gate0 = Promise.withResolvers<undefined>();
    const gate1 = Promise.withResolvers<undefined>();
    const gate2 = Promise.withResolvers<undefined>();
    const finishGate = Promise.withResolvers<undefined>();
    rpc.watchSession.mockImplementation(
        createGatedDeltaStream(
            LIVE_MS,
            gate0.promise,
            gate1.promise,
            gate2.promise,
            finishGate.promise,
        ),
    );

    renderActive();
    expect(await screen.findByText("Historical A2")).toBeDefined();

    const clockSpy = vi.spyOn(ui, "formatClockTime");
    const sending = useActiveSessionStore
        .getState()
        .send(
            {
                providerId: "p1",
                model: "m1",
                webSearchMode: WebSearchMode.TOOL,
                params: create(RequestParamsSchema),
            },
            "Live question",
        );

    await screen.findByText("Live question");
    expect(regenerateDisabledStates()).toEqual([true, true]);

    gate0.resolve(undefined);
    await screen.findByText(/chunk-0/u);
    gate1.resolve(undefined);
    await screen.findByText(/chunk-1/u);
    gate2.resolve(undefined);
    await screen.findByText(/chunk-2/u);

    finishGate.resolve(undefined);
    await sending;

    await waitFor(() => {
        expect(regenerateDisabledStates()).toEqual([false, false, false]);
    });
    expect(
        countHistoricalCalls(
            clockSpy.mock.calls,
            new Set([HIST_1_MS, HIST_2_MS]),
        ),
    ).toBe(0);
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
    expect(await screen.findByText("Internal error")).toBeDefined();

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
    useActiveSessionStore.setState({ live: openLive([]) });
    await user.click(
        await screen.findByRole("button", { name: /First question/u }),
    );
    expect(composer()).toHaveProperty("value", "");
    useActiveSessionStore.setState({ live: null });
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
                    failure: providerFailure("Upstream 500"),
                    providerId: "p-err",
                    model: "m-err",
                }),
            ],
            "a1",
        ),
    );

    const { rerender } = renderActive({ modelOptions: [], providers: [] });
    expect(
        await screen.findByText(
            "The provider failed or is overloaded, try again or switch models",
        ),
    ).toBeDefined();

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
                branch: { case: "parentMessageId", value: "a0" },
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
                paramCatalog={defaultCatalog}
                onOpenProviders={vi.fn<() => void>()}
                onOpenProvider={vi.fn<(providerId: string) => void>()}
                onNewSession={vi.fn<() => void>()}
            />
        </TooltipProvider>,
    );

    await user.click(screen.getByRole("button", { name: "Switch model" }));
    expect(
        await screen.findByRole("searchbox", { name: "Search models…" }),
    ).toBeDefined();
    await user.keyboard("{Escape}");

    rpc.sendInput.mockRejectedValueOnce(new Error("retry boom"));
    await user.click(screen.getByRole("button", { name: "Retry with m1" }));
    expect(await screen.findByText("Internal error")).toBeDefined();

    await user.click(screen.getByRole("button", { name: "Retry with m1" }));
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenLastCalledWith(
            expect.objectContaining({
                providerId: "p1",
                model: "m1",
                branch: { case: "parentMessageId", value: "a0" },
            }),
            expect.anything(),
        );
    });

    rpc.listMessages.mockResolvedValueOnce(
        history(
            [
                protoMessage("u0", "user", "First"),
                protoMessage("a0", "assistant", "", {
                    parentId: "u0",
                    status: MessageStatus.ERROR,
                    failure: providerFailure("Root error"),
                    providerId: "p-err",
                    model: "m-err",
                }),
            ],
            "a0",
        ),
    );
    await useActiveSessionStore.getState().open("c2");
    expect(
        await screen.findByText(
            "The provider failed or is overloaded, try again or switch models",
        ),
    ).toBeDefined();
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

it("shows a failure line under every failed reply and offers the actions of the last one", async () => {
    const user = userEvent.setup();
    const onOpenProvider = vi.fn<(providerId: string) => void>();
    const onNewSession = vi.fn<() => void>();
    rpc.listMessages.mockResolvedValue(
        history(
            [
                protoMessage("u0", "user", "First"),
                protoMessage("a0", "assistant", "", {
                    parentId: "u0",
                    status: MessageStatus.ERROR,
                    failure: create(FailureSchema, {
                        kind: {
                            case: "invalidArgument",
                            value: {
                                reason: InvalidArgument_Reason.CONTEXT_LIMIT,
                            },
                        },
                    }),
                }),
                protoMessage("u1", "user", "Second", { parentId: "a0" }),
                protoMessage("a1", "assistant", "", {
                    parentId: "u1",
                    status: MessageStatus.ERROR,
                    failure: create(FailureSchema, {
                        kind: {
                            case: "unauthenticated",
                            value: {
                                reason: Unauthenticated_Reason.API_KEY_INVALID,
                            },
                        },
                        detail: "upstream 401",
                    }),
                }),
            ],
            "a1",
        ),
    );

    renderActive({ onOpenProvider, onNewSession });

    expect(
        await screen.findByText(
            "The conversation is longer than the model's context window, start a new session or switch models",
        ),
    ).toBeDefined();
    expect(
        screen.getByText(
            "The API key is invalid, update it in the provider settings",
        ),
    ).toBeDefined();
    expect(screen.queryByRole("button", { name: "New session" })).toBeNull();
    expect(screen.queryByText("upstream 401")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Show details" }));

    expect(screen.getByText("upstream 401")).toBeDefined();

    await user.click(
        screen.getByRole("button", { name: "Open provider settings" }),
    );
    expect(onOpenProvider).toHaveBeenCalledExactlyOnceWith("p1");
});

it("offers no actions for a failed turn whose failure maps to none", async () => {
    rpc.listMessages.mockResolvedValue(
        history(
            [
                protoMessage("u1", "user", "Hello"),
                protoMessage("a1", "assistant", "", {
                    parentId: "u1",
                    status: MessageStatus.ERROR,
                    failure: create(FailureSchema, {
                        kind: { case: "internal", value: {} },
                        detail: "db: closed",
                    }),
                }),
            ],
            "a1",
        ),
    );

    renderActive();

    expect(await screen.findByText("Internal error")).toBeDefined();
    expect(screen.queryByRole("button", { name: /^Retry/u })).toBeNull();
    expect(screen.queryByRole("button", { name: "Switch model" })).toBeNull();
});

it("renders streaming step, queued count, steer, follow-up, abort error toast, and reconnect indicators", async () => {
    const user = userEvent.setup();
    renderActive();
    await waitFor(() => {
        expect(rpc.listMessages).toHaveBeenCalled();
    });

    const abort = vi
        .fn<() => Promise<void>>()
        .mockRejectedValueOnce(new ConnectError("down", Code.Unavailable))
        .mockResolvedValueOnce();
    const steer = vi.fn<(target: TurnTarget, c: string) => Promise<void>>(() =>
        Promise.resolve(),
    );
    useActiveSessionStore.setState({
        abort,
        steer,
        messages: [
            protoMessage("u1", "user", "Run it"),
            protoMessage("a1", "assistant", "", {
                parentId: "u1",
                blocks: [
                    {
                        kind: {
                            case: "toolCall",
                            value: { id: "c1", name: "bash", arguments: "{}" },
                        },
                    },
                ],
            }),
        ].map((init) => create(MessageSchema, init)),
        leafId: "a1",
        live: {
            ...openLive([]),
            queued: [
                create(QueuedInputSchema, {
                    messageId: "q1",
                    content: "queued",
                    providerId: "p1",
                    model: "m1",
                    delivery: InputDelivery.FOLLOW_UP,
                }),
            ],
        },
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
    expect(
        await screen.findByText("Connection failed, try again"),
    ).toBeDefined();

    useActiveSessionStore.setState({
        live: { ...openLive([]), reconnecting: true },
    });
    expect(await screen.findAllByText("Reconnecting…")).toHaveLength(2);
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
                paramCatalog={defaultCatalog}
                onOpenProviders={vi.fn<() => void>()}
                onOpenProvider={vi.fn<(providerId: string) => void>()}
                onNewSession={vi.fn<() => void>()}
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
                paramCatalog={defaultCatalog}
                onOpenProviders={vi.fn<() => void>()}
                onOpenProvider={vi.fn<(providerId: string) => void>()}
                onNewSession={vi.fn<() => void>()}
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
    expect(await screen.findByText("Internal error")).toBeDefined();
});

it("ignores Ctrl+K inside composer and regenerates settled turns on sibling branch", async () => {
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
                branch: { case: "fromRoot", value: true },
            }),
            expect.anything(),
        );
    });
    await waitFor(() => {
        expect(useActiveSessionStore.getState().live).toBeNull();
    });

    rerender(
        <TooltipProvider>
            <Toaster />
            <ActiveSessionView
                sessionId="c1"
                modelOptions={[]}
                providers={[]}
                paramCatalog={defaultCatalog}
                onOpenProviders={vi.fn<() => void>()}
                onOpenProvider={vi.fn<(providerId: string) => void>()}
                onNewSession={vi.fn<() => void>()}
            />
        </TooltipProvider>,
    );
    act(() => {
        useActiveSessionStore.setState({
            messages: [
                protoMessage("u-no-m", "user", "No model"),
                protoMessage("a-no-m", "assistant", "Settled without model", {
                    parentId: "u-no-m",
                    providerId: "",
                    model: "",
                }),
                protoMessage("u-saved", "user", "Saved model turn", {
                    parentId: "a-no-m",
                }),
                protoMessage(
                    "a-saved",
                    "assistant",
                    "Settled with saved model",
                    {
                        parentId: "u-saved",
                        providerId: "p-saved",
                        model: "m-saved",
                    },
                ),
            ].map((init) => create(MessageSchema, init)),
            leafId: "a-saved",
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
                branch: { case: "parentMessageId", value: "a-no-m" },
            }),
            expect.anything(),
        );
    });
});

it("opens the advanced parameter pane from the plus menu and sends switched-on RequestParams", async () => {
    const user = userEvent.setup();
    renderActive({
        providers: [
            {
                id: "p1",
                name: "Acme",
                enabled: true,
                apiFormat: ApiFormat.OPENAI,
                models: [
                    create(ModelSchema, {
                        id: "m1",
                        name: "m1",
                        enabled: true,
                        capabilities: create(ModelCapabilitiesSchema, {
                            tools: true,
                        }),
                        params: [
                            create(ParamSpecSchema, {
                                key: "temperature",
                                domain: {
                                    case: "floatRange",
                                    value: { min: 0, max: 2 },
                                },
                            }),
                        ],
                    }),
                ],
            },
        ],
    });
    await waitFor(() => {
        expect(rpc.listMessages).toHaveBeenCalled();
    });
    await user.click(screen.getByRole("button", { name: "More options" }));
    await user.click(
        await screen.findByRole("menuitemcheckbox", {
            name: "Advanced parameters",
        }),
    );

    await user.click(
        await screen.findByRole("switch", { name: "Temperature" }),
    );
    await user.type(composer(), "warm{Enter}");
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalledWith(
            expect.objectContaining({
                content: "warm",
                webSearchMode: WebSearchMode.TOOL,
                params: create(RequestParamsSchema, {
                    values: {
                        temperature: create(ParamValueSchema, {
                            kind: { case: "floatVal", value: 0 },
                        }),
                    },
                }),
            }),
            expect.anything(),
        );
    });
});
