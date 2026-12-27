import {
    act,
    fireEvent,
    render,
    screen,
    waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import type { InputDisposition } from "@/gen/wire/InputDisposition";
import type { ListMessagesReply } from "@/gen/wire/ListMessagesReply";
import type { Session } from "@/gen/wire/Session";
import type { SessionFrame } from "@/gen/wire/SessionFrame";
import type { Workspace } from "@/gen/wire/Workspace";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import {
    wireCapabilities,
    wireEvent,
    wireFrame,
    wireMessages,
    wireModel,
    wireProvider,
    wireSession,
} from "@/testing/wire";
import { Toaster, TooltipProvider } from "@/ui";

import { useActiveSessionStore } from "../store";
import { NewSessionStage } from "./NewSessionStage";
import type { NewSessionStageProps } from "./NewSessionStage";

const rpc = vi.hoisted(() => ({
    createSession:
        vi.fn<(req: { directories: string[] }) => Promise<Session>>(),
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
    listWorkspaces: vi.fn<() => Promise<Workspace[]>>(),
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
                sendInput: rpc.sendInput,
            }),
            watchSession: rpc.watchSession,
        },
        sessionClient: {
            createSession: rpc.createSession,
            listWorkspaces: rpc.listWorkspaces,
            getDraft: rpc.getDraft,
            setDraft: rpc.setDraft,
        },
    };
});

const defaultProviders = [
    wireProvider({
        id: "p1",
        models: [
            wireModel({
                id: "m1",
                name: "m1",
                enabled: true,
                capabilities: wireCapabilities({ tools: true }),
            }),
        ],
    }),
];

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
                providers={defaultProviders}
                onOpenProviders={vi.fn<() => void>()}
                {...props}
            />
        </TooltipProvider>,
    );

beforeEach(() => {
    useActiveSessionStore.getState().reset();
    useActiveSessionStore.setState({ drafts: {} });
    localStorage.clear();
    vi.resetAllMocks();
    rpc.createSession.mockResolvedValue(createdSession("new"));
    rpc.listMessages.mockResolvedValue(wireMessages());
    rpc.sendInput.mockResolvedValue({
        messageId: "u1",
        disposition: "started",
    });
    rpc.watchSession.mockImplementation(doneStream);
    rpc.listWorkspaces.mockResolvedValue([]);
    rpc.getDraft.mockResolvedValue("");
    rpc.setDraft.mockResolvedValue();
});

it("atomically creates a session, adopts request choices, notifies onSessionCreated, and preserves draft on failure", async () => {
    const user = userEvent.setup();
    const onSessionCreated = vi.fn<(id: string) => void>();

    localStorage.setItem(
        "lemma.recentDirectories",
        JSON.stringify(["/work/custom", "/work/alpha"]),
    );
    const { rerender } = renderStage({ onSessionCreated });
    await user.click(screen.getByRole("button", { name: "Default workspace" }));
    await user.click(await screen.findByRole("option", { name: /custom/u }));
    await user.click(await screen.findByRole("option", { name: /alpha/u }));
    await user.keyboard("{Escape}");

    const composer = screen.getByRole("textbox", { name: "Type a message…" });
    await user.type(composer, "start here");
    await user.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalled();
    });
    expect(rpc.createSession).toHaveBeenCalledWith({
        directories: ["/work/alpha", "/work/custom"],
    });
    expect(onSessionCreated).toHaveBeenCalledWith("new");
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
    expect(document.activeElement).toBe(failedComposer);

    rerender(
        <TooltipProvider>
            <Toaster />
            <NewSessionStage
                providers={[]}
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

it("creates one session when the message is submitted again before the first is created", async () => {
    const user = userEvent.setup();
    const created = Promise.withResolvers<Session>();
    rpc.createSession.mockReturnValue(created.promise);
    const onSessionCreated = vi.fn<(id: string) => void>();
    renderStage({ onSessionCreated });
    const composer = screen.getByRole("textbox", { name: "Type a message…" });
    await user.type(composer, "start once");
    const send = screen.getByRole("button", { name: "Send" });

    act(() => {
        fireEvent.keyDown(composer, { key: "Enter" });
        fireEvent.keyDown(composer, { key: "Enter" });
        fireEvent.click(send);
        fireEvent.click(send);
    });
    expect(composer).toHaveProperty("disabled", true);
    created.resolve(createdSession("new"));

    await waitFor(() => {
        expect(onSessionCreated).toHaveBeenCalledWith("new");
    });
    expect(rpc.createSession).toHaveBeenCalledOnce();
    expect(rpc.sendInput).toHaveBeenCalledOnce();
});
