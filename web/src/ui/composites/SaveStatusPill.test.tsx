import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ComponentProps } from "react";
import { expect, it, vi } from "vitest";

import { SaveStatusHost } from "./SaveStatusHost";
import { SaveStatusPill } from "./SaveStatusPill";

type Props = ComponentProps<typeof SaveStatusPill>;

const props = (patch: Partial<Props>): Props => ({
    state: "idle",
    retryable: true,
    onRetry: () => {},
    onRevert: () => {},
    children: "Connection failed",
    ...patch,
});

const announced = () => screen.getByRole("status").textContent;
const failedButton = () =>
    screen.queryByRole("button", { name: "Save failed" });
const check = () => document.querySelector("[data-slot=drawn-check]");

it("announces settled saves only and keeps its layers mounted", () => {
    const { rerender } = render(<SaveStatusPill {...props({})} />);
    const pill = document.querySelector<HTMLElement>(
        "[data-slot=save-status-pill]",
    );
    expect(pill?.dataset.hidden).toBeDefined();
    expect(announced()).toBe("");

    rerender(<SaveStatusPill {...props({ state: "saving" })} />);
    expect(pill?.dataset.hidden).toBeUndefined();
    expect(announced()).toBe("");
    const spinner = document.querySelector("[data-slot=spinner]");

    rerender(<SaveStatusPill {...props({ state: "saved" })} />);
    expect(announced()).toBe("Saved");
    expect(document.querySelector("[data-slot=spinner]")).toBe(spinner);
    expect(failedButton()).toBeNull();
});

it("draws the check again each time a save succeeds after another state", () => {
    const { rerender } = render(
        <SaveStatusPill {...props({ state: "saved" })} />,
    );
    const first = check();

    rerender(<SaveStatusPill {...props({ state: "saved" })} />);
    expect(check()).toBe(first);
    rerender(<SaveStatusPill {...props({ state: "saving" })} />);
    expect(check()).toBe(first);
    rerender(<SaveStatusPill {...props({ state: "saved" })} />);
    expect(check()).not.toBe(first);
});

it("opens the reasons of a failure with a retry and a revert", async () => {
    const user = userEvent.setup();
    const onRetry = vi.fn<() => void>();
    const onRevert = vi.fn<() => void>();
    render(
        <SaveStatusPill {...props({ state: "failed", onRetry, onRevert })} />,
    );
    expect(announced()).toBe("Save failed");
    const open = async () => {
        await user.click(failedButton()!);
        return within(
            await screen.findByRole("dialog", { name: "Save failed" }),
        );
    };

    const reasons = await open();
    expect(reasons.getByText("Connection failed")).toBeDefined();
    await user.click(reasons.getByRole("button", { name: "Retry" }));
    expect(onRetry).toHaveBeenCalledOnce();
    await vi.waitFor(() => {
        expect(screen.queryByRole("dialog")).toBeNull();
    });

    await user.click(
        (await open()).getByRole("button", { name: "Revert changes" }),
    );
    expect(onRevert).toHaveBeenCalledOnce();
});

it("leaves a refused field to announce itself and offers no retry", async () => {
    const user = userEvent.setup();
    render(
        <SaveStatusPill {...props({ state: "failed", retryable: false })} />,
    );
    expect(announced()).toBe("");

    await user.click(failedButton()!);

    expect(
        await screen.findByRole("button", { name: "Revert changes" }),
    ).toBeDefined();
    expect(screen.queryByRole("button", { name: "Retry" })).toBeNull();
});

it("floats in the host around the page instead of the page itself", () => {
    render(
        <SaveStatusHost>
            <section aria-label="Page">
                <SaveStatusPill {...props({ state: "saved" })} />
            </section>
        </SaveStatusHost>,
    );

    expect(
        within(screen.getByRole("region", { name: "Page" })).queryByRole(
            "status",
        ),
    ).toBeNull();
    expect(
        screen.getByRole("status").closest("[data-slot=save-status-host]"),
    ).not.toBeNull();
});
