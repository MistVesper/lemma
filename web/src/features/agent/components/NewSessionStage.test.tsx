import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import type { ModelProviderGroup } from "@/features/provider";
import type { InputDisposition } from "@/gen/wire/InputDisposition";
import type { ListMessagesReply } from "@/gen/wire/ListMessagesReply";
import type { Session } from "@/gen/wire/Session";
import type { SessionFrame } from "@/gen/wire/SessionFrame";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import {
    wireCapabilities,
    wireEvent,
    wireFrame,
    wireModel,
    wireSession,
} from "@/testing/wire";
import { Toaster, TooltipProvider } from "@/ui";

import { useActiveSessionStore } from "../store";
import type { ModelSelection } from "../useModelSelection";
import { NewSessionStage } from "./NewSessionStage";
import type { NewSessionStageProps } from "./NewSessionStage";
import type { SessionDirectoryControl } from "./SessionDirectoryPicker";

const rpc = vi.hoisted(() => ({
    createSession: vi.fn<(req: { directory?: string }) => Promise<Session>>(),
    listMessages:
        vi.fn<(req: { sessionId: string }) => Promise<ListMessagesReply>>(),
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
                afterSeq: number;
                epoch: number;
            }) => AsyncIterable<SessionFrame>
        >(),
    getDraft: vi.fn<(req: { sessionId?: string }) => Promise<string>>(),
    setDraft:
        vi.fn<(req: { sessionId?: string; text: string }) => Promise<void>>(),
}));

vi.mock("@/rpc/clients", () => ({
    agentClient: { sendInput: rpc.sendInput, watchSession: rpc.watchSession },
    sessionClient: {
        createSession: rpc.createSession,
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
        apiFormat: "openai",
        models: [
            wireModel({
                id: "m1",
                name: "m1",
                enabled: true,
                capabilities: wireCapabilities({ tools: true }),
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
    yield wireFrame([wireEvent(1, { case: "turnDone" })]);
};

const createdSession = (id: string) => wireSession({ id });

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
                {...props}
            />
        </TooltipProvider>,
    );

beforeEach(() => {
    useActiveSessionStore.getState().reset();
    localStorage.clear();
    vi.resetAllMocks();
    rpc.createSession.mockResolvedValue(createdSession("new"));
    rpc.listMessages.mockResolvedValue({ messages: [] });
    rpc.sendInput.mockResolvedValue({
        messageId: "u1",
        disposition: "started",
    });
    rpc.watchSession.mockImplementation(doneStream);
    rpc.getDraft.mockResolvedValue("");
    rpc.setDraft.mockResolvedValue();
});

it("atomically creates a session, adopts request choices, notifies onSessionCreated, and preserves draft on failure", async () => {
    const user = userEvent.setup();
    const onSessionCreated = vi.fn<(id: string) => void>();

    const { rerender } = renderStage({
        directoryControl: {
            directory: "/work/custom",
            recentDirectories: [],
            canPickDirectory: false,
        },
        onSessionCreated,
    });

    const composer = screen.getByRole("textbox", { name: "Type a message…" });
    await user.type(composer, "start here");
    await user.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalled();
    });
    expect(rpc.createSession).toHaveBeenCalledWith({
        directory: "/work/custom",
    });
    expect(onSessionCreated).toHaveBeenCalledWith("new");
    expect(rpc.listMessages).not.toHaveBeenCalled();
    expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
        sessionId: "new",
        content: "start here",
        providerId: "p1",
        model: "m1",
        webSearchMode: "tool",
    });
    expect(localStorage.getItem("lemma.request")).toBeNull();
    expect(localStorage.getItem("lemma.request.new")).not.toBeNull();

    rpc.createSession.mockRejectedValueOnce(new RpcError(ENGINE_DISCONNECTED));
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
                onSessionCreated={onSessionCreated}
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
    rpc.getDraft.mockResolvedValue("stored idea");
    rpc.createSession.mockResolvedValue(createdSession("created"));
    renderStage();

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
