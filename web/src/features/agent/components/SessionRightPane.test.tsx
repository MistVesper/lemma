import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";

import type { StepDetail } from "@/gen/surface/StepDetail";
import type { StepView } from "@/gen/surface/StepView";
import { surfaceStep, surfaceTurn } from "@/testing/surface";

import { selectVisibleRightPane } from "../session-view";
import type { PaneSelection } from "../session-view";
import { useActiveSessionStore } from "../store";
import { ComposerDock } from "./ComposerDock";
import { SessionRightPane } from "./SessionRightPane";

const state = () => useActiveSessionStore.getState();

const showSteps = (...steps: StepView[]) =>
    useActiveSessionStore.setState({ turns: [surfaceTurn({ steps })] });

const inspect = (step: Partial<StepView>, detail: StepDetail) => {
    const shown = surfaceStep(step);
    act(() => {
        showSteps(shown);
        useActiveSessionStore.setState({
            rightPane: { mode: "step", stepId: shown.id },
            inspectedDetail: detail,
        });
    });
};

const renderPane = (pane: PaneSelection) => {
    const onClose = vi.fn<() => void>();
    render(
        <SessionRightPane
            pane={pane}
            params={[]}
            onSelectTreeRow={vi.fn<() => void>()}
            onChangeParam={vi.fn<() => void>()}
            onClose={onClose}
        />,
    );
    return { onClose };
};

afterEach(() => {
    useActiveSessionStore.getState().reset();
    vi.restoreAllMocks();
});

it("shows the verb, title, note, and detail of the inspected step", () => {
    inspect(
        { label: { case: "read" }, argument: "src/app.ts" },
        { case: "code", value: { code: "hello" } },
    );
    renderPane({ mode: "step", stepId: "a1:0" });
    expect(screen.getByText("Read")).toBeDefined();
    expect(
        screen.getByRole("heading", { level: 2, name: "src/app.ts" }),
    ).toBeDefined();
    expect(screen.getByText("hello")).toBeDefined();

    inspect(
        {
            label: { case: "thinking" },
            argument: "First line",
            plainArgument: true,
        },
        { case: "prose", value: "First line\n\nSecond" },
    );
    expect(
        screen.getByRole("heading", { level: 2, name: "Thought" }),
    ).toBeDefined();
    expect(screen.getByText("Second")).toBeDefined();

    inspect(
        { label: { case: "tool", value: "grep" }, isError: true, via: "x" },
        { case: "output", value: "err" },
    );
    expect(screen.getByText("grep")).toBeDefined();
    expect(screen.getByText("Failed")).toBeDefined();
    expect(screen.queryByText("x")).toBeNull();
    expect(screen.getByText("err").className).toContain("text-danger");
});

it("shows a waiting notice only while a running step has empty output", () => {
    inspect(
        { label: { case: "shell" }, argument: "ls", state: "running" },
        { case: "output", value: "" },
    );
    const { container } = render(
        <SessionRightPane
            pane={{ mode: "step", stepId: "a1:0" }}
            params={[]}
            onSelectTreeRow={vi.fn<() => void>()}
            onChangeParam={vi.fn<() => void>()}
            onClose={vi.fn<() => void>()}
        />,
    );
    expect(screen.getByText("Waiting for result…")).toBeDefined();
    expect(container.querySelector("pre")).toBeNull();

    inspect(
        { label: { case: "shell" }, argument: "ls", state: "running" },
        { case: "output", value: "ok" },
    );
    expect(screen.queryByText("Waiting for result…")).toBeNull();
    expect(screen.getByText("ok").tagName).toBe("PRE");

    inspect(
        { label: { case: "shell" }, argument: "ls", state: "done" },
        { case: "output", value: "" },
    );
    expect(screen.queryByText("Waiting for result…")).toBeNull();
    expect(container.querySelector("pre")).not.toBeNull();
});

it("lists web sources that share a URL without a duplicate key warning", () => {
    const consoleError = vi.spyOn(console, "error");
    const source = { url: "https://h.test", snippet: "" };
    inspect(
        { label: { case: "search" }, argument: "lemma", via: "ddg" },
        {
            case: "web",
            value: {
                note: "Search summary",
                sources: [
                    { ...source, title: "First excerpt" },
                    { ...source, title: "Second excerpt", snippet: "More" },
                ],
            },
        },
    );
    renderPane({ mode: "step", stepId: "a1:0" });

    expect(screen.getByText("ddg")).toBeDefined();
    expect(screen.getByText("Search summary")).toBeDefined();
    expect(screen.getByText("First excerpt")).toBeDefined();
    expect(screen.getByRole("link", { name: /Second excerpt/u })).toBeDefined();
    expect(screen.getByText("More")).toBeDefined();
    expect(consoleError).not.toHaveBeenCalled();
});

it("names a code block without a language", () => {
    renderPane({ mode: "code", code: "plain", language: "" });

    expect(
        screen.getByRole("heading", { level: 2, name: "Code" }),
    ).toBeDefined();
    expect(screen.getByText("plain")).toBeDefined();
});

it("shows the request parameter pane and its empty state", async () => {
    const user = userEvent.setup();
    const { onClose } = renderPane({ mode: "params" });

    expect(
        screen.getByRole("heading", { level: 2, name: "Request parameters" }),
    ).toBeDefined();
    expect(
        screen.getByText("No request parameters for this model"),
    ).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalledOnce();
});

it("shows one pane at a time and an inspected step while the path has it", () => {
    showSteps(surfaceStep({ id: "a1:0" }));
    const visible = () => selectVisibleRightPane(state());
    const step = { mode: "step", stepId: "a1:0" };

    state().openStep("a1:0");
    expect(visible()).toEqual(step);
    useActiveSessionStore.setState({
        inspectedDetail: { case: "prose", value: "One" },
    });
    state().openStep("a1:0");
    expect(state().inspectedDetail).not.toBeNull();
    state().togglePane("tree");
    expect(visible()).toEqual({ mode: "tree" });
    expect(state().inspectedDetail).toBeNull();
    state().togglePane("params");
    expect(visible()).toEqual({ mode: "params" });
    state().togglePane("params");
    expect(visible()).toBeUndefined();

    state().openStep("a1:0");
    showSteps(surfaceStep({ id: "a2:0" }));
    expect(visible()).toBeUndefined();
    showSteps(surfaceStep({ id: "a1:0" }));
    expect(visible()).toEqual(step);
    state().openCode("x = 1", "py");
    expect(visible()).toEqual({ mode: "code", code: "x = 1", language: "py" });
    state().reset();
    expect(state().rightPane).toBeNull();
});

it("docks the actions of a failed turn in their order", () => {
    const onAction = vi.fn<() => void>();
    render(
        <ComposerDock
            dock={{
                case: "turnFailed",
                value: {
                    questionId: "u1",
                    failure: { case: "engineDisconnected" },
                    actions: ["retry", "switchModel"],
                },
            }}
            retryModel="m1"
            onCancelRewind={onAction}
            onRetry={onAction}
            onSwitchModel={onAction}
            onOpenProviderSettings={onAction}
            onNewSession={onAction}
        />,
    );

    expect(
        screen.getAllByRole("button").map((button) => button.textContent),
    ).toEqual(["Retry with m1", "Switch model"]);
});
