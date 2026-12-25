import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { surfaceStep } from "@/testing/surface";

import { StepTimeline } from "./StepTimeline";

it("expands into its steps, marks the inspected one, and selects a step", async () => {
    const user = userEvent.setup();
    const onSelectStep = vi.fn<(stepId: string) => void>();
    render(
        <StepTimeline
            steps={[
                surfaceStep({
                    id: "a1:0",
                    label: { case: "thinking" },
                    argument: "",
                    plainArgument: true,
                    state: "running",
                }),
                surfaceStep({
                    id: "a1:1",
                    label: { case: "read" },
                    argument: "src/index.ts",
                }),
                surfaceStep({
                    id: "a1:2",
                    label: { case: "tool", value: "grep" },
                    argument: "foo",
                    isError: true,
                }),
                surfaceStep({
                    id: "a1:3",
                    argument: "npm test",
                    isError: true,
                    selfHealed: true,
                }),
                surfaceStep({
                    id: "a1:4",
                    label: { case: "search" },
                    argument: "lemma",
                    via: "tavily",
                }),
            ]}
            summary={{
                thinking: { running: false, totalMs: 1200 },
                actions: [
                    { case: "read", value: "index.ts" },
                    { case: "used", value: "grep" },
                    { case: "searchedWeb" },
                ],
            }}
            activeStepId="a1:1"
            onSelectStep={onSelectStep}
        />,
    );

    const toggle = screen.getByRole("button", {
        name: "Thought 1.2s · read index.ts · grep · searched the web Failed 5 steps",
    });
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    await user.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    expect(toggle.textContent).not.toContain("Failed");

    expect(screen.getByRole("button", { name: /Thinking…/u })).toBeDefined();
    const read = screen.getByRole("button", { name: /src\/index\.ts/u });
    expect(read.dataset.active).toBe("");
    const grep = screen.getByRole("button", { name: /^grep\s*foo\s*Failed$/u });
    expect(grep.dataset.active).toBeUndefined();
    expect(screen.getByText("Failed · fixed later")).toBeDefined();
    expect(screen.getByText("tavily")).toBeDefined();

    await user.click(grep);
    expect(onSelectStep).toHaveBeenCalledExactlyOnceWith("a1:2");
});

it("names no failure while collapsed once a later call fixed it", () => {
    render(
        <StepTimeline
            steps={[
                surfaceStep({ id: "a1:0", isError: true, selfHealed: true }),
                surfaceStep({ id: "a1:1" }),
            ]}
            summary={{ actions: [{ case: "searchedWeb" }] }}
            activeStepId={undefined}
            onSelectStep={vi.fn<(stepId: string) => void>()}
        />,
    );

    expect(
        screen.getByRole("button", { name: "searched the web 2 steps" }),
    ).toBeDefined();
});
