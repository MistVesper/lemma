import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { ComposerDock } from "./ComposerDock";

it("ellipsizes a long model ID after the start of the retry label", async () => {
    const user = userEvent.setup();
    const onRetry = vi.fn<() => void>();
    const model = "m".repeat(65);
    render(
        <ComposerDock
            dock={{
                case: "turnFailed",
                value: {
                    failure: { case: "engineDisconnected" },
                    actions: ["retry"],
                },
            }}
            retryModel={model}
            onCancelRewind={vi.fn<() => void>()}
            onRetry={onRetry}
            onSwitchModel={vi.fn<() => void>()}
            onOpenProviderSettings={vi.fn<() => void>()}
            onNewSession={vi.fn<() => void>()}
        />,
    );

    const retry = screen.getByRole("button", { name: `Retry with ${model}` });
    expect(retry.classList.contains("max-w-full")).toBe(true);
    expect(retry.classList.contains("min-w-0")).toBe(true);
    expect(
        screen.getByText(`Retry with ${model}`).classList.contains("truncate"),
    ).toBe(true);
    await user.click(retry);
    expect(onRetry).toHaveBeenCalledOnce();
});

it("uses the plain retry label when no model is selected", () => {
    render(
        <ComposerDock
            dock={{
                case: "turnFailed",
                value: {
                    failure: { case: "engineDisconnected" },
                    actions: ["retry"],
                },
            }}
            onCancelRewind={vi.fn<() => void>()}
            onRetry={vi.fn<() => void>()}
            onSwitchModel={vi.fn<() => void>()}
            onOpenProviderSettings={vi.fn<() => void>()}
            onNewSession={vi.fn<() => void>()}
        />,
    );

    expect(screen.getByRole("button", { name: "Retry" })).toBeDefined();
});
