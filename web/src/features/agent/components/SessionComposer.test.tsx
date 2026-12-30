import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ComponentProps } from "react";
import { beforeEach, expect, it, vi } from "vitest";

import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { toast, Toaster } from "@/ui/primitives/sonner";
import { TooltipProvider } from "@/ui/primitives/tooltip";

import { useActiveSessionStore } from "../store";
import { RunBar } from "./RunBar";
import { SessionComposer } from "./SessionComposer";

type Props = ComponentProps<typeof SessionComposer>;

const rpc = vi.hoisted(() => ({
    getDraft: vi.fn<(req: { sessionId?: string }) => Promise<string>>(),
    setDraft:
        vi.fn<(req: { sessionId?: string; text: string }) => Promise<void>>(),
}));

vi.mock("@/rpc/clients", () => ({
    agentClient: {},
    sessionClient: { getDraft: rpc.getDraft, setDraft: rpc.setDraft },
}));

const renderComposer = (props: Partial<Props>) => {
    const base: Props = {
        sessionKey: "s1",
        streaming: false,
        disabled: false,
        needsModel: false,
        footerStart: <span>Directory</span>,
        modelControl: <span>Model</span>,
    };
    const element = (next: Partial<Props>) => (
        <TooltipProvider>
            <Toaster />
            <SessionComposer
                {...base}
                {...next}
            />
        </TooltipProvider>
    );
    const view = render(element(props));
    return {
        rerender: (next: Partial<Props>) => view.rerender(element(next)),
        unmount: view.unmount,
    };
};

beforeEach(() => {
    useActiveSessionStore.setState({ drafts: {} });
    toast.dismiss();
    rpc.getDraft.mockReset().mockResolvedValue("");
    rpc.setDraft.mockReset().mockResolvedValue();
});

it("submits trimmed draft on Enter, supports follow-up and steer while streaming, and guards IME/Shift+Enter", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn<(text: string) => void>();
    const onSteer = vi.fn<(text: string) => void>();
    const { rerender } = renderComposer({ onSubmit, onSteer });

    const textarea = screen.getByRole("textbox", { name: "Type a message…" });
    expect(screen.getByRole("button", { name: "Send" })).toHaveProperty(
        "disabled",
        true,
    );
    expect(screen.queryByRole("button", { name: "Steer" })).toBeNull();
    expect(screen.getByText("Directory")).toBeDefined();
    expect(screen.getByText("Model")).toBeDefined();

    fireEvent.keyDown(textarea, { key: "Enter" });
    await user.type(textarea, "  hello  ");
    expect(useActiveSessionStore.getState().drafts.s1).toBe("  hello  ");

    fireEvent.compositionStart(textarea);
    fireEvent.keyDown(textarea, { key: "Enter" });
    fireEvent.compositionEnd(textarea);
    fireEvent.keyDown(textarea, { key: "Enter", shiftKey: true });
    expect(onSubmit).not.toHaveBeenCalled();

    fireEvent.keyDown(textarea, { key: "Enter" });
    expect(onSubmit).toHaveBeenLastCalledWith("hello");

    await user.click(screen.getByRole("button", { name: "Send" }));
    expect(onSubmit).toHaveBeenCalledTimes(2);

    rerender({ onSubmit, onSteer, streaming: true });
    await user.click(screen.getByRole("button", { name: "Steer" }));
    expect(onSteer).toHaveBeenCalledWith("hello");

    await user.click(screen.getByRole("button", { name: "Follow up" }));
    expect(onSubmit).toHaveBeenCalledTimes(3);

    rerender({ streaming: true });
    expect(screen.queryByRole("button", { name: "Steer" })).toBeNull();
    fireEvent.keyDown(textarea, { key: "Enter" });
    await user.click(screen.getByRole("button", { name: "Follow up" }));
    expect(onSubmit).toHaveBeenCalledTimes(3);
});

it("focuses the input when the focus trigger changes and shows the dock, and the run bar", async () => {
    const user = userEvent.setup();
    const onStop = vi.fn<() => void>();
    const { rerender } = renderComposer({ focusTrigger: 0 });
    const textarea = screen.getByRole("textbox", { name: "Type a message…" });
    expect(document.activeElement).not.toBe(textarea);

    rerender({
        focusTrigger: 1,
        streaming: true,
        dock: <span>Retry dock</span>,
        runBar: (
            <RunBar
                run={{
                    startedAt: Date.now() - 1500,
                    replying: false,
                    queuedCount: 2,
                    reconnecting: false,
                }}
                onStop={onStop}
            />
        ),
    });
    expect(document.activeElement).toBe(textarea);
    expect(screen.getByText("Retry dock")).toBeDefined();
    expect(screen.getByText("Thinking…")).toBeDefined();
    expect(screen.getByText("2 queued")).toBeDefined();
    expect(screen.getByText(/^\d+\.\ds$/u)).toBeDefined();

    await user.click(screen.getByRole("button", { name: "Stop" }));
    expect(onStop).toHaveBeenCalledTimes(1);

    rerender({
        runBar: (
            <RunBar
                run={{
                    runningTool: "bash",
                    replying: false,
                    queuedCount: 0,
                    reconnecting: true,
                }}
                onStop={onStop}
            />
        ),
    });
    expect(screen.getByText("Reconnecting…")).toBeDefined();
    expect(screen.queryByText(/queued/u)).toBeNull();
    expect(screen.queryByText(/^\d+\.\ds$/u)).toBeNull();
});

it.each([
    { runningTool: "bash", replying: false, label: "Running bash…" },
    { replying: true, label: "Replying…" },
    { replying: false, label: "Thinking…" },
])("shows $label for what the run does", ({ label, ...activity }) => {
    render(
        <RunBar
            run={{ ...activity, queuedCount: 0, reconnecting: false }}
            onStop={vi.fn<() => void>()}
        />,
    );

    expect(screen.getByText(label)).toBeDefined();
});

it("disables the input without a model", () => {
    useActiveSessionStore.getState().setDraft("s1", "hello");
    renderComposer({ disabled: true, needsModel: true });

    const textarea = screen.getByRole("textbox", {
        name: "Set up a model to start",
    });
    expect(textarea).toHaveProperty("disabled", true);
    expect(screen.getByRole("button", { name: "Send" })).toHaveProperty(
        "disabled",
        true,
    );
});

it("asks for control on a click anywhere on the locked composer", async () => {
    const user = userEvent.setup();
    const onTakeControl = vi.fn<() => void>();
    const { rerender } = renderComposer({
        lock: { takingControl: false, onTakeControl },
    });

    expect(screen.getByText("Controlled elsewhere")).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Take over" }));
    expect(onTakeControl).toHaveBeenCalledOnce();

    rerender({ lock: { takingControl: true, onTakeControl } });
    expect(screen.queryByText("Controlled elsewhere")).toBeNull();
    const taking = screen.getByRole("button", { name: "Taking over…" });
    expect(taking.getAttribute("aria-busy")).toBe("true");
    await user.click(taking);
    expect(onTakeControl).toHaveBeenCalledOnce();
});

it("shows the stored draft of each session and saves the typed draft when the session changes or the composer closes", async () => {
    const user = userEvent.setup();
    rpc.getDraft.mockResolvedValueOnce("half");
    const { rerender, unmount } = renderComposer({ sessionKey: "stored" });

    const textarea = await screen.findByDisplayValue("half");
    await user.type(textarea, " done");
    rerender({ sessionKey: "other" });
    await user.type(textarea, "next");
    unmount();

    const savedFor = (sessionId: string) =>
        rpc.setDraft.mock.calls.filter(([req]) => req.sessionId === sessionId);
    await waitFor(() => {
        expect(savedFor("other")).toEqual([
            [{ sessionId: "other", text: "next" }],
        ]);
    });
    expect(savedFor("stored")).toEqual([
        [{ sessionId: "stored", text: "half done" }],
    ]);
    expect(rpc.getDraft.mock.calls).toEqual([
        [{ sessionId: "stored" }],
        [{ sessionId: "other" }],
    ]);
});

it("reports a failed draft load and a failed draft save with their reasons", async () => {
    const user = userEvent.setup();
    const down = new RpcError(ENGINE_DISCONNECTED);
    rpc.getDraft.mockRejectedValueOnce(down);
    rpc.setDraft.mockRejectedValue(down);
    const { rerender } = renderComposer({ sessionKey: "unreachable" });

    expect(
        await screen.findByText("Connection failed. Try again."),
    ).toBeDefined();
    await user.type(screen.getByRole("textbox"), "lost");
    rerender({ sessionKey: "next" });

    expect(
        await screen.findByText(
            "Draft not saved: Connection failed. Try again.",
        ),
    ).toBeDefined();
});

it("shows nothing when a draft save was canceled", async () => {
    const user = userEvent.setup();
    rpc.setDraft.mockRejectedValue(new DOMException("canceled", "AbortError"));
    const { rerender } = renderComposer({ sessionKey: "first" });

    await user.type(screen.getByRole("textbox"), "lost");
    rerender({ sessionKey: "next" });

    await waitFor(() => {
        expect(rpc.setDraft).toHaveBeenCalled();
    });
    const tick = Promise.withResolvers<number>();
    setTimeout(() => tick.resolve(0), 0);
    await tick.promise;

    expect(screen.queryByText(/Draft not saved/u)).toBeNull();
});
