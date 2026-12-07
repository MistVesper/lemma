import { TooltipProvider } from "@lemma/ui";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ComponentProps } from "react";
import { beforeEach, expect, it, vi } from "vitest";

import { useActiveSessionStore } from "../store";
import { SessionComposer } from "./SessionComposer";

type Props = ComponentProps<typeof SessionComposer>;

const renderComposer = (props: Partial<Props>) => {
    const base: Props = {
        sessionKey: "s1",
        streaming: false,
        model: { providerId: "p1", model: "m1" },
        providers: [],
        modelPickerOpen: false,
        onModelPickerOpenChange: vi.fn<(open: boolean) => void>(),
        onSelectModel: vi.fn<Props["onSelectModel"]>(),
        onOpenProviders: vi.fn<() => void>(),
        directorySlot: <span>Directory</span>,
    };
    const element = (next: Partial<Props>) => (
        <TooltipProvider>
            <SessionComposer
                {...base}
                {...next}
            />
        </TooltipProvider>
    );
    const view = render(element(props));
    return { rerender: (next: Partial<Props>) => view.rerender(element(next)) };
};

beforeEach(() => {
    useActiveSessionStore.getState().reset();
});

it("submits trimmed draft on Enter, supports follow-up and steer while streaming, and guards IME/Shift+Enter", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn<(text: string) => void>();
    const onSteer = vi.fn<(text: string) => void>();
    const { rerender } = renderComposer({
        onSubmit,
        onSteer,
        trailingFooter: <span>Tree</span>,
    });

    const textarea = screen.getByRole("textbox", { name: "Type a message…" });
    expect(screen.getByRole("button", { name: "Send" })).toHaveProperty(
        "disabled",
        true,
    );
    expect(screen.queryByRole("button", { name: "Steer" })).toBeNull();
    expect(screen.getByText("Directory")).toBeDefined();
    expect(screen.getByText("Tree")).toBeDefined();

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

it("focuses the input when the focus trigger changes and shows the dock, running bar, and queued count", async () => {
    const user = userEvent.setup();
    const onStop = vi.fn<() => void>();
    const { rerender } = renderComposer({ focusTrigger: 0 });
    const textarea = screen.getByRole("textbox", { name: "Type a message…" });
    expect(document.activeElement).not.toBe(textarea);

    rerender({
        focusTrigger: 1,
        streaming: true,
        dock: <span>Retry dock</span>,
        running: {
            stepLabel: "Thinking",
            queuedCount: 2,
            startedAtMs: Date.now() - 1500,
            warn: false,
            onStop,
        },
    });
    expect(document.activeElement).toBe(textarea);
    expect(screen.getByText("Retry dock")).toBeDefined();
    expect(screen.getByText("Thinking")).toBeDefined();
    expect(screen.getByText("2 queued")).toBeDefined();
    expect(screen.getByText(/^\d+\.\ds$/u)).toBeDefined();

    await user.click(screen.getByRole("button", { name: "Stop" }));
    expect(onStop).toHaveBeenCalledTimes(1);

    rerender({
        running: {
            stepLabel: "Reconnecting",
            queuedCount: 0,
            warn: true,
            onStop,
        },
    });
    expect(screen.getByText("Reconnecting")).toBeDefined();
    expect(screen.queryByText(/queued/u)).toBeNull();
    expect(screen.queryByText(/^\d+\.\ds$/u)).toBeNull();
});

it("disables the input without a model", () => {
    useActiveSessionStore.getState().setDraft("s1", "hello");
    renderComposer({ model: null });

    const textarea = screen.getByRole("textbox", {
        name: "Configure a provider and model to start…",
    });
    expect(textarea).toHaveProperty("disabled", true);
    expect(screen.getByRole("button", { name: "Send" })).toHaveProperty(
        "disabled",
        true,
    );
});
