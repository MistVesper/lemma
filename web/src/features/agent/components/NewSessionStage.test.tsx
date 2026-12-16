import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import type { ModelProviderGroup } from "@/features/provider";
import {
    InputDisposition,
    SessionEventSchema,
    WatchSessionResponseSchema,
    WebSearchMode,
} from "@/gen/lemma/v1/agent_pb";
import type { WatchSessionResponse } from "@/gen/lemma/v1/agent_pb";
import {
    ApiFormat,
    ModelCapabilitiesSchema,
    ModelSchema,
} from "@/gen/lemma/v1/provider_pb";
import { ListMessagesResponseSchema } from "@/gen/lemma/v1/session_pb";
import type { ListMessagesResponse } from "@/gen/lemma/v1/session_pb";
import { Toaster, TooltipProvider } from "@/ui";

import { useActiveSessionStore } from "../store";
import type { ModelSelection } from "../useModelSelection";
import { NewSessionStage } from "./NewSessionStage";
import type { NewSessionStageProps } from "./NewSessionStage";
import type { SessionDirectoryControl } from "./SessionDirectoryPicker";

const rpc = vi.hoisted(() => ({
    listMessages:
        vi.fn<(req: { sessionId: string }) => Promise<ListMessagesResponse>>(),
    sendInput:
        vi.fn<
            (req: {
                sessionId: string;
                content: string;
                providerId: string;
                model: string;
            }) => Promise<{ messageId: string; disposition: InputDisposition }>
        >(),
    watchSession:
        vi.fn<
            (req: {
                sessionId: string;
                afterSeq: bigint;
                epoch: bigint;
            }) => AsyncIterable<WatchSessionResponse>
        >(),
    getDraft:
        vi.fn<(req: { sessionId?: string }) => Promise<{ text: string }>>(),
    setDraft:
        vi.fn<
            (req: { sessionId?: string; text: string }) => Promise<unknown>
        >(),
}));

vi.mock("@/rpc/clients", () => ({
    agentClient: { sendInput: rpc.sendInput, watchSession: rpc.watchSession },
    sessionClient: {
        listMessages: rpc.listMessages,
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

const defaultDirectoryControl: SessionDirectoryControl = {
    directory: undefined,
    recentDirectories: ["/work/alpha"],
    canPickDirectory: false,
};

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

const renderStage = (props: Partial<NewSessionStageProps> = {}) =>
    render(
        <TooltipProvider>
            <Toaster />
            <NewSessionStage
                directoryControl={defaultDirectoryControl}
                modelOptions={defaultOptions}
                providers={defaultProviders}
                paramCatalog={[]}
                onOpenProviders={vi.fn<() => void>()}
                onCreateSession={() => Promise.resolve("new")}
                {...props}
            />
        </TooltipProvider>,
    );

beforeEach(() => {
    useActiveSessionStore.getState().reset();
    localStorage.clear();
    vi.resetAllMocks();
    rpc.listMessages.mockResolvedValue(
        create(ListMessagesResponseSchema, { messages: [] }),
    );
    rpc.sendInput.mockResolvedValue({
        messageId: "u1",
        disposition: InputDisposition.STARTED,
    });
    rpc.watchSession.mockImplementation(doneStream);
    rpc.getDraft.mockResolvedValue({ text: "" });
    rpc.setDraft.mockResolvedValue({});
});

it("atomically creates a session, adopts request choices, notifies onSessionCreated, and preserves draft on failure", async () => {
    const user = userEvent.setup();
    const onCreateSession = vi.fn<(directory?: string) => Promise<string>>(() =>
        Promise.resolve("new"),
    );
    const onSessionCreated = vi.fn<(id: string) => void>();

    const { rerender } = renderStage({
        directoryControl: {
            directory: "/work/custom",
            recentDirectories: [],
            canPickDirectory: false,
        },
        onCreateSession,
        onSessionCreated,
    });

    const composer = screen.getByRole("textbox", { name: "Type a message…" });
    await user.type(composer, "start here");
    await user.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalled();
    });
    expect(onCreateSession).toHaveBeenCalledWith("/work/custom");
    expect(onSessionCreated).toHaveBeenCalledWith("new");
    expect(rpc.listMessages).not.toHaveBeenCalled();
    expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
        sessionId: "new",
        content: "start here",
        providerId: "p1",
        model: "m1",
        webSearchMode: WebSearchMode.TOOL,
    });
    expect(localStorage.getItem("lemma.request")).toBeNull();
    expect(localStorage.getItem("lemma.request.new")).not.toBeNull();

    rerender(
        <TooltipProvider>
            <Toaster />
            <NewSessionStage
                directoryControl={defaultDirectoryControl}
                modelOptions={defaultOptions}
                providers={defaultProviders}
                paramCatalog={[]}
                onOpenProviders={vi.fn<() => void>()}
                onCreateSession={() =>
                    Promise.reject(new ConnectError("down", Code.Unavailable))
                }
            />
        </TooltipProvider>,
    );
    const failedComposer = screen.getByRole("textbox", {
        name: "Type a message…",
    });
    await user.type(failedComposer, "keep on failure");
    await user.click(screen.getByRole("button", { name: "Send" }));
    expect(
        await screen.findByText("Connection failed, try again"),
    ).toBeDefined();
    expect(failedComposer).toHaveProperty("value", "keep on failure");

    rerender(
        <TooltipProvider>
            <Toaster />
            <NewSessionStage
                directoryControl={defaultDirectoryControl}
                modelOptions={[]}
                providers={[]}
                paramCatalog={[]}
                onOpenProviders={vi.fn<() => void>()}
                onCreateSession={onCreateSession}
            />
        </TooltipProvider>,
    );
    expect(
        screen.getByRole("textbox", {
            name: "Configure a provider and model to start…",
        }),
    ).toHaveProperty("disabled", true);
});

it("restores the stored draft of the session not created yet and clears it once the session starts", async () => {
    const user = userEvent.setup();
    rpc.getDraft.mockResolvedValue({ text: "stored idea" });
    renderStage({ onCreateSession: () => Promise.resolve("created") });

    await screen.findByDisplayValue("stored idea");
    rpc.setDraft.mockClear();
    await user.click(screen.getByRole("button", { name: "Send" }));

    await waitFor(() => {
        expect(rpc.setDraft).toHaveBeenCalledWith({ text: "" });
    });
    expect(rpc.getDraft).toHaveBeenCalledWith({});
    expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
        sessionId: "created",
        content: "stored idea",
    });
});
