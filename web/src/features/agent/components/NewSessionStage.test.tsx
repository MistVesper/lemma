import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { Toaster, TooltipProvider } from "@lemma/ui";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import type { ModelProviderGroup } from "@/features/provider";
import {
    InputDisposition,
    SessionEventSchema,
    WebSearchMode,
} from "@/gen/lemma/v1/agent_pb";
import { OpenaiChatFeaturesSchema } from "@/gen/lemma/v1/openai_chat_pb";
import { ListMessagesResponseSchema } from "@/gen/lemma/v1/session_pb";
import type { ListMessagesResponse } from "@/gen/lemma/v1/session_pb";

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
            }) => AsyncIterable<{ event?: unknown }>
        >(),
}));

vi.mock("@/rpc/clients", () => ({
    agentClient: { sendInput: rpc.sendInput, watchSession: rpc.watchSession },
    sessionClient: { listMessages: rpc.listMessages },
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

const defaultDirectoryControl: SessionDirectoryControl = {
    directory: undefined,
    recentDirectories: ["/work/alpha"],
    canPickDirectory: false,
};

const doneStream = async function* () {
    await Promise.resolve();
    yield {
        event: create(SessionEventSchema, {
            seq: 1n,
            kind: { case: "turnDone", value: {} },
        }),
    };
};

const renderStage = (props: Partial<NewSessionStageProps> = {}) =>
    render(
        <TooltipProvider>
            <Toaster />
            <NewSessionStage
                directoryControl={defaultDirectoryControl}
                modelOptions={defaultOptions}
                providers={defaultProviders}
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
});

it("creates a new session without pre-send listMessages, preserves draft on failure, and disables without models", async () => {
    const user = userEvent.setup();
    const onCreateSession = vi.fn<(directory?: string) => Promise<string>>(() =>
        Promise.resolve("new"),
    );

    const { rerender } = renderStage({
        directoryControl: {
            directory: "/work/custom",
            recentDirectories: [],
            canPickDirectory: false,
        },
        onCreateSession,
    });

    const composer = screen.getByRole("textbox", { name: "Type a message…" });
    await user.type(composer, "start here");
    await user.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() => {
        expect(rpc.sendInput).toHaveBeenCalled();
    });
    expect(onCreateSession).toHaveBeenCalledWith("/work/custom");
    expect(rpc.listMessages).toHaveBeenCalledTimes(1);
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
