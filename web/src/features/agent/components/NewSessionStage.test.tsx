import {
    act,
    fireEvent,
    render,
    screen,
    waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ComponentProps } from "react";
import { beforeEach, expect, it, vi } from "vitest";

import type { InputDisposition } from "@/gen/wire/InputDisposition";
import type { ListMessagesReply } from "@/gen/wire/ListMessagesReply";
import type { ModelChoice } from "@/gen/wire/ModelChoice";
import type { SessionFrame } from "@/gen/wire/SessionFrame";
import type { SessionSettings } from "@/gen/wire/SessionSettings";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { loadFailed, LOADING, ready } from "@/store/loaded-hook";
import {
    wireCapabilities,
    wireEvent,
    wireFrame,
    wireMessages,
    wireModel,
    wireProvider,
} from "@/testing/wire";
import { toast, Toaster } from "@/ui/primitives/sonner";
import { TooltipProvider } from "@/ui/primitives/tooltip";

import type { FollowSession } from "../active-session-state";
import { EMPTY_SESSION_SETTINGS } from "../session-request";
import { forgetSession, useActiveSessionStore } from "../store";
import { NewSessionStage } from "./NewSessionStage";

const rpc = vi.hoisted(() => ({
    listMessages:
        vi.fn<(req: { sessionId: string }) => Promise<ListMessagesReply>>(),
    sendInput:
        vi.fn<
            (req: {
                sessionId: string;
                content: string;
                endpointId: string;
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
    releaseControl: vi.fn<(req: { sessionId: string }) => Promise<void>>(),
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

const createSession = vi.fn<(settings?: SessionSettings) => Promise<string>>();
const followSession: FollowSession = () => () => {};

vi.mock("@/rpc/clients", async () => {
    const { executeWith } = await import("@/testing/engine");
    return {
        agentClient: {
            execute: executeWith({
                listMessages: rpc.listMessages,
                sendInput: rpc.sendInput,
                releaseControl: rpc.releaseControl,
            }),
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

const stage = (props: Partial<ComponentProps<typeof NewSessionStage>> = {}) => (
    <TooltipProvider>
        <Toaster />
        <NewSessionStage
            providers={ready(defaultProviders)}
            defaultModel={undefined}
            onRetryProviders={vi.fn<() => void>()}
            createSession={createSession}
            followSession={followSession}
            directoryControl={<span>Directory control</span>}
            onOpenProviders={vi.fn<() => void>()}
            {...props}
        />
    </TooltipProvider>
);

const renderStage = (
    props: Partial<ComponentProps<typeof NewSessionStage>> = {},
) => render(stage(props));

beforeEach(() => {
    useActiveSessionStore.getState().reset();
    forgetSession("");
    forgetSession("new");
    forgetSession("created");
    forgetSession("unseen");
    useActiveSessionStore.setState({ drafts: {}, sessionSettings: {} });
    localStorage.clear();
    vi.resetAllMocks();
    toast.dismiss();
    createSession.mockResolvedValue("new");
    rpc.listMessages.mockResolvedValue(wireMessages());
    rpc.sendInput.mockResolvedValue({
        messageId: "u1",
        disposition: "started",
    });
    rpc.watchSession.mockImplementation(doneStream);
    rpc.getDraft.mockResolvedValue("");
    rpc.releaseControl.mockResolvedValue();
    rpc.setDraft.mockResolvedValue();
    rpc.getSessionSettings.mockResolvedValue(EMPTY_SESSION_SETTINGS);
    rpc.setSessionSettings.mockResolvedValue();
});

it("atomically creates a session, adopts request choices, notifies onSessionCreated, and preserves draft on failure", async () => {
    const user = userEvent.setup();
    const onSessionCreated = vi.fn<(id: string) => void>();

    const { rerender } = renderStage({ onSessionCreated });
    expect(screen.getByText("Directory control")).toBeDefined();

    const composer = screen.getByRole("textbox", { name: "Type a message…" });
    await user.type(composer, "start here");
    await user.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalled();
    });
    const pinned: SessionSettings = {
        model: { endpointId: "p1:openai-chat-completions", model: "m1" },
        webSearchMode: "tool",
        params: {},
    };
    expect(createSession).toHaveBeenCalledExactlyOnceWith(pinned);
    expect(onSessionCreated).toHaveBeenCalledWith("new");
    expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
        sessionId: "new",
        content: "start here",
        endpointId: "p1:openai-chat-completions",
        model: "m1",
        webSearchMode: "tool",
    });
    expect(
        useActiveSessionStore.getState().sessionSettings[""],
    ).toBeUndefined();
    expect(useActiveSessionStore.getState().sessionSettings["new"]).toEqual(
        pinned,
    );

    createSession.mockRejectedValueOnce(new RpcError(ENGINE_DISCONNECTED));
    const failedComposer = screen.getByRole("textbox", {
        name: "Type a message…",
    });
    await user.type(failedComposer, "keep on failure");
    await user.click(screen.getByRole("button", { name: "Send" }));
    expect(
        await screen.findByText("Connection failed. Try again."),
    ).toBeDefined();
    expect(failedComposer).toHaveProperty("value", "keep on failure");
    expect(document.activeElement).toBe(failedComposer);

    rerender(stage({ providers: ready([]), onSessionCreated }));
    expect(
        screen.getByRole("textbox", { name: "Set up a model to start" }),
    ).toHaveProperty("disabled", true);
});

it("restores the stored draft of the session not created yet and clears it once the session starts", async () => {
    const user = userEvent.setup();
    rpc.getDraft.mockResolvedValue("stored idea");
    createSession.mockResolvedValue("created");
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
    const created = Promise.withResolvers<string>();
    createSession.mockReturnValue(created.promise);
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
    created.resolve("new");

    await waitFor(() => {
        expect(onSessionCreated).toHaveBeenCalledWith("new");
    });
    expect(createSession).toHaveBeenCalledOnce();
    expect(rpc.sendInput).toHaveBeenCalledOnce();
});

it("waits for the providers and offers a retry when they cannot be loaded", async () => {
    const user = userEvent.setup();
    const onRetryProviders = vi.fn<() => void>();
    rpc.getDraft.mockResolvedValue("typed before");
    const { rerender } = render(
        stage({ providers: LOADING, onRetryProviders }),
    );
    const composer = await screen.findByDisplayValue("typed before");
    const expectWaiting = () => {
        expect(composer).toHaveProperty("disabled", true);
        expect(composer).toHaveProperty("value", "typed before");
        expect(composer).toHaveProperty("placeholder", "Type a message…");
    };
    expectWaiting();
    expect(screen.getByRole("button", { name: "Loading…" })).toHaveProperty(
        "disabled",
        true,
    );
    expect(screen.queryByRole("button", { name: "Retry" })).toBeNull();

    const failure = new RpcError(ENGINE_DISCONNECTED);
    rerender(stage({ providers: loadFailed(failure), onRetryProviders }));
    expectWaiting();
    expect(screen.getByText("Connection failed. Try again.")).toBeDefined();
    expect(screen.getByRole("button", { name: "Select model" })).toHaveProperty(
        "disabled",
        true,
    );
    await user.click(screen.getByRole("button", { name: "Retry" }));
    expect(onRetryProviders).toHaveBeenCalledOnce();

    rerender(stage({ onRetryProviders }));
    expect(composer).toHaveProperty("disabled", false);
    expect(screen.getByRole("button", { name: "m1" })).toBeDefined();
});

const submitPending = async () => {
    const user = userEvent.setup();
    const created = Promise.withResolvers<string>();
    createSession.mockReturnValueOnce(created.promise);
    const onSessionCreated = vi.fn<(id: string) => void>();
    const view = renderStage({ onSessionCreated });
    await user.type(
        screen.getByRole("textbox", { name: "Type a message…" }),
        "ask in passing{Enter}",
    );
    expect(createSession).toHaveBeenCalledOnce();
    return { user, created, onSessionCreated, view };
};

it("asks the question of a stage left before its session was created without opening it", async () => {
    const { user, created, onSessionCreated, view } = await submitPending();

    view.unmount();
    rpc.getDraft.mockResolvedValue("ask in passing");
    const onLaterCreated = vi.fn<(id: string) => void>();
    renderStage({ onSessionCreated: onLaterCreated });
    const composer = await screen.findByDisplayValue("ask in passing");
    expect(composer).toHaveProperty("disabled", false);
    await user.clear(composer);
    await user.type(composer, "a fresh idea");
    created.resolve("unseen");

    await waitFor(() => {
        expect(rpc.releaseControl).toHaveBeenCalledWith({
            sessionId: "unseen",
        });
    });
    expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({
        sessionId: "unseen",
        content: "ask in passing",
        endpointId: "p1:openai-chat-completions",
    });
    expect(composer).toHaveProperty("value", "a fresh idea");
    expect(useActiveSessionStore.getState().openSession.case).toBe("closed");
    expect(onSessionCreated).not.toHaveBeenCalled();
    expect(onLaterCreated).not.toHaveBeenCalled();
});

it("reports a creation that failed after its stage was left", async () => {
    const { created, onSessionCreated, view } = await submitPending();

    view.unmount();
    rpc.getDraft.mockResolvedValue("ask in passing");
    renderStage();
    created.reject(new RpcError(ENGINE_DISCONNECTED));

    expect(
        await screen.findByText("Connection failed. Try again."),
    ).toBeDefined();
    expect(useActiveSessionStore.getState().drafts).toEqual({
        "": "ask in passing",
    });
    expect(onSessionCreated).not.toHaveBeenCalled();
    expect(rpc.sendInput).not.toHaveBeenCalled();
});

it("prefers the stored model over a carried one and the engine default, and clears both after creation", async () => {
    const user = userEvent.setup();
    const m1: ModelChoice = {
        endpointId: "p1:openai-chat-completions",
        model: "m1",
    };
    const m2: ModelChoice = {
        endpointId: "p1:openai-chat-completions",
        model: "m2",
    };
    const m3: ModelChoice = {
        endpointId: "p1:openai-chat-completions",
        model: "m3",
    };
    const threeModels = [
        wireProvider({
            id: "p1",
            models: [
                wireModel({ id: "m1", name: "M1" }),
                wireModel({ id: "m2", name: "M2" }),
                wireModel({ id: "m3", name: "M3" }),
            ],
        }),
    ];

    const { rerender } = renderStage({
        providers: ready(threeModels),
        defaultModel: m2,
    });
    expect(screen.getByRole("button", { name: "M2" })).toBeDefined();

    act(() => {
        useActiveSessionStore.getState().carryModel(m3);
    });
    expect(screen.getByRole("button", { name: "M3" })).toBeDefined();

    await user.click(screen.getByRole("button", { name: "M3" }));
    await user.click(await screen.findByRole("option", { name: /M1/u }));
    expect(screen.getByRole("button", { name: "M1" })).toBeDefined();
    expect(rpc.setSessionSettings).toHaveBeenLastCalledWith({
        settings: { model: m1, params: {} },
    });
    expect(useActiveSessionStore.getState().carriedModel).toBeNull();

    act(() => {
        useActiveSessionStore.getState().carryModel(m3);
    });
    expect(screen.getByRole("button", { name: "M1" })).toBeDefined();

    await user.type(
        screen.getByRole("textbox", { name: "Type a message…" }),
        "first{Enter}",
    );
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalledOnce();
    });
    expect(rpc.sendInput.mock.lastCall?.[0]).toMatchObject({ model: "m1" });
    expect(createSession.mock.lastCall?.[0]?.model).toEqual(m1);
    await waitFor(() => {
        expect(rpc.setSessionSettings).toHaveBeenLastCalledWith({
            settings: EMPTY_SESSION_SETTINGS,
        });
    });
    expect(useActiveSessionStore.getState().carriedModel).toBeNull();

    rerender(stage({ providers: ready(threeModels), defaultModel: m2 }));
    expect(screen.getByRole("button", { name: "M2" })).toBeDefined();
});

it("restores the stored model of the session not created yet", async () => {
    const chosen: ModelChoice = {
        endpointId: "p1:openai-chat-completions",
        model: "m2",
    };
    rpc.getSessionSettings.mockResolvedValue({ model: chosen, params: {} });
    renderStage({
        providers: ready([
            wireProvider({
                id: "p1",
                models: [
                    wireModel({ id: "m1", name: "M1" }),
                    wireModel({ id: "m2", name: "M2" }),
                ],
            }),
        ]),
    });
    expect(await screen.findByRole("button", { name: "M2" })).toBeDefined();
});
