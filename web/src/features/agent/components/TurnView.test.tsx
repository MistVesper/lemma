import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { ReplyView } from "@/gen/surface/ReplyView";
import type { TurnView as Turn } from "@/gen/surface/TurnView";
import { surfaceStep, surfaceTurn } from "@/testing/surface";

import { useActiveSessionStore } from "../store";
import { TurnView } from "./TurnView";
import type { TurnViewProps } from "./TurnView";

const paragraphText =
    (text: string) =>
    (_content: string, element: Element | null): boolean =>
        element?.tagName === "P" && element.textContent === text;

const reply = (init: Partial<ReplyView> = {}): ReplyView => ({
    messageId: "a1",
    text: "",
    endpointId: "p1:openai-chat-completions",
    model: "m1",
    contentFiltered: false,
    ...init,
});

const renderTurn = (turn: Partial<Turn>, props: Partial<TurnViewProps> = {}) =>
    render(
        <TurnView
            turn={surfaceTurn(turn)}
            activeStepId={undefined}
            onInspectStep={vi.fn<TurnViewProps["onInspectStep"]>()}
            onInspectCode={vi.fn<TurnViewProps["onInspectCode"]>()}
            onRegenerate={vi.fn<(questionId: string) => void>()}
            {...props}
        />,
    );

beforeEach(() => {
    useActiveSessionStore.setState(({ status }) => ({
        status: { ...status, edit: { case: "available" } },
    }));
});

afterEach(() => {
    useActiveSessionStore.getState().reset();
});

/** The rows of the token breakdown on screen, such as `["Input", "1,240"]`. */
const breakdown = async () =>
    (await screen.findAllByRole("term")).map((term) => [
        term.textContent,
        term.nextElementSibling?.textContent,
    ]);

it("shows the model and duration of a settled reply, regenerates it, and inspects its steps", async () => {
    const user = userEvent.setup();
    const onInspectStep = vi.fn<(stepId: string) => void>();
    const onRegenerate = vi.fn<(questionId: string) => void>();
    renderTurn(
        {
            questionId: "u7",
            question: "Check project",
            reply: reply({ text: "All done", model: "gpt-5", elapsedMs: 2400 }),
            steps: [
                surfaceStep({
                    id: "a1:0",
                    label: { case: "write" },
                    argument: "src/out.ts",
                }),
                surfaceStep({ id: "a1:1", argument: "pwd" }),
                surfaceStep({
                    id: "a1:2",
                    label: { case: "fetch" },
                    argument: "https://example.com",
                }),
            ],
            summary: {
                actions: [
                    { case: "wrote", value: "out.ts" },
                    { case: "ran", value: "pwd" },
                    { case: "fetchedWeb" },
                ],
            },
        },
        { onInspectStep, onRegenerate },
    );

    expect(screen.getByText("Check project")).toBeDefined();
    expect(screen.getByText("gpt-5 · 2.4s")).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Regenerate" }));
    expect(onRegenerate).toHaveBeenCalledExactlyOnceWith("u7");

    await user.click(
        screen.getByRole("button", {
            name: /Wrote out\.ts · Ran pwd · Fetched page\s*3 steps/u,
        }),
    );
    await user.click(screen.getByRole("button", { name: /^Shell\s*pwd$/u }));
    expect(onInspectStep).toHaveBeenCalledExactlyOnceWith("a1:1");
});

it("shows the tokens of a turn and breaks them down on click", async () => {
    const user = userEvent.setup();
    renderTurn({
        reply: reply({ text: "Answer", model: "gpt-5", elapsedMs: 2400 }),
        usage: {
            input: 12_400,
            output: 340,
            cache_read: 11_000,
            cache_write: 0,
            reasoning: 200,
        },
    });

    await user.click(
        screen.getByRole("button", {
            name: "gpt-5 · 2.4s · 12.4k in · 340 out",
        }),
    );

    expect(await breakdown()).toEqual([
        ["Input", "12,400"],
        ["Cache read", "11,000"],
        ["Cache write", "0"],
        ["Output", "340"],
        ["Reasoning", "200"],
    ]);
});

it("breaks down only the token parts the provider reported, from the keyboard too", async () => {
    const user = userEvent.setup();
    renderTurn(
        {
            reply: reply({ messageId: "a1", text: "", model: "gpt-5" }),
            usage: { input: 1240, output: 56 },
        },
        { onRegenerate: undefined },
    );

    await user.tab();
    await user.keyboard("{Enter}");

    expect(
        screen.getByRole("button", { name: "gpt-5 · 1.2k in · 56 out" }),
    ).toBeDefined();
    expect(await breakdown()).toEqual([
        ["Input", "1,240"],
        ["Output", "56"],
    ]);
});

it("offers no regeneration without a selected model", () => {
    renderTurn(
        { reply: reply({ text: "Answer" }) },
        { onRegenerate: undefined },
    );

    expect(screen.getByRole("button", { name: "Copy" })).toBeDefined();
    expect(screen.queryByRole("button", { name: "Regenerate" })).toBeNull();
});

it("shows a streaming reply without settled actions", () => {
    renderTurn({
        state: { case: "open" },
        reply: reply({ text: "Streaming reply" }),
    });

    expect(screen.getByText(paragraphText("Streaming reply"))).toBeDefined();
    expect(screen.queryByRole("button", { name: "Copy" })).toBeNull();
});

it("notes a stopped turn at the time of its question", () => {
    renderTurn({
        askedAt: new Date(2026, 9, 31, 14, 5).getTime(),
        state: { case: "aborted" },
        steps: [surfaceStep()],
        summary: { thinking: { running: true }, actions: [] },
    });

    expect(screen.getByText("14:05")).toBeDefined();
    expect(screen.getByText("Generation stopped")).toBeDefined();
    expect(screen.getByRole("button", { name: /Thinking…/u })).toBeDefined();
});

it("copies and regenerates a stopped reply", async () => {
    const user = userEvent.setup();
    const onRegenerate = vi.fn<(questionId: string) => void>();
    renderTurn(
        {
            questionId: "u7",
            state: { case: "aborted" },
            reply: reply({ text: "Partial" }),
        },
        { onRegenerate },
    );

    expect(screen.getByText("Generation stopped")).toBeDefined();
    expect(screen.getByRole("button", { name: "Copy" })).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Regenerate" }));
    expect(onRegenerate).toHaveBeenCalledExactlyOnceWith("u7");
});

it("offers a turn stopped before any text only regeneration", () => {
    renderTurn({ questionId: "u7", state: { case: "aborted" } });

    expect(screen.queryByRole("button", { name: "Copy" })).toBeNull();
    expect(screen.getByRole("button", { name: "Regenerate" })).toBeDefined();
});

it("shows a failure line with its detail under a failed reply", async () => {
    const user = userEvent.setup();
    const detail = "stream ended without a terminal event";
    renderTurn({
        state: {
            case: "failed",
            value: {
                case: "answered",
                value: { reason: "reply_interrupted", detail },
            },
        },
        reply: reply({ text: "Partial" }),
    });

    expect(screen.getByText(paragraphText("Partial"))).toBeDefined();
    expect(
        screen.getByText("The reply was interrupted. Try again."),
    ).toBeDefined();
    expect(screen.queryByText(detail)).toBeNull();
    await user.click(screen.getByRole("button", { name: "Show details" }));
    expect(screen.getByText(detail)).toBeDefined();
});

it("notes a filtered reply", () => {
    renderTurn({ reply: reply({ text: "Cut short", contentFiltered: true }) });

    expect(
        screen.getByText("The provider's content policy stopped this reply"),
    ).toBeDefined();
});
