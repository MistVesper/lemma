import { create } from "@bufbuild/protobuf";
import { act, render, renderHook, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";

import type { ParamState } from "@/features/provider";
import {
    MessageRole,
    MessageSchema,
    MessageStatus,
} from "@/gen/lemma/v1/session_pb";

import type { ConversationTurn } from "../conversation";
import type { SessionTreeRow } from "../session-tree";
import type { TurnStep } from "../step-details";
import { useSessionRightPane } from "../useSessionRightPane";
import { ComposerDock } from "./ComposerDock";
import { SessionRightPane } from "./SessionRightPane";

const makeStep = (patch: Partial<TurnStep>): TurnStep => ({
    id: "s1",
    kind: "tool",
    toolName: "bash",
    argument: "ls",
    plainArgument: false,
    isError: false,
    selfHealed: false,
    state: "done",
    detail: { kind: "output", text: "ok" },
    ...patch,
});

const NO_PARAMS = {
    params: [],
    onChangeParam: vi.fn<(name: string, state: ParamState) => void>(),
};

afterEach(() => {
    vi.restoreAllMocks();
});

it("renders SessionRightPane localized verbs, code/web/output bodies, and ComposerDock fallbacks", async () => {
    const user = userEvent.setup();
    const onSelectTreeRow = vi.fn<(id: string) => void>();
    const onSaveLabel = vi.fn<(id: string, label: string) => void>();
    const onClose = vi.fn<() => void>();

    const { rerender } = render(
        <SessionRightPane
            pane={{
                mode: "step",
                step: makeStep({
                    id: "s-code-nolang",
                    toolName: "read_file",
                    argument: "",
                    detail: { kind: "code", code: "hello" },
                }),
            }}
            onSelectTreeRow={onSelectTreeRow}
            onSaveLabel={onSaveLabel}
            {...NO_PARAMS}
            onClose={onClose}
        />,
    );
    expect(
        screen.getByRole("heading", { level: 2, name: "read_file" }),
    ).toBeDefined();

    rerender(
        <SessionRightPane
            pane={{
                mode: "step",
                step: makeStep({
                    id: "s-write",
                    toolName: "write_file",
                    argument: "out.txt",
                    detail: { kind: "output", text: "wrote" },
                }),
            }}
            onSelectTreeRow={onSelectTreeRow}
            onSaveLabel={onSaveLabel}
            {...NO_PARAMS}
            onClose={onClose}
        />,
    );
    expect(screen.getByText("write")).toBeDefined();

    rerender(
        <SessionRightPane
            pane={{
                mode: "step",
                step: makeStep({
                    id: "s-fetch",
                    toolName: "web_fetch",
                    argument: "https://example.com",
                    detail: { kind: "output", text: "fetched" },
                }),
            }}
            onSelectTreeRow={onSelectTreeRow}
            onSaveLabel={onSaveLabel}
            {...NO_PARAMS}
            onClose={onClose}
        />,
    );
    expect(screen.getByText("fetch")).toBeDefined();

    rerender(
        <SessionRightPane
            pane={{
                mode: "step",
                step: makeStep({
                    id: "s-web-nosnip",
                    toolName: undefined,
                    argument: "",
                    via: "ddg",
                    detail: {
                        kind: "web",
                        note: "Search summary",
                        hits: [
                            {
                                title: "Hit",
                                url: "https://h.test",
                                snippet: "",
                            },
                        ],
                    },
                }),
            }}
            onSelectTreeRow={onSelectTreeRow}
            onSaveLabel={onSaveLabel}
            {...NO_PARAMS}
            onClose={onClose}
        />,
    );
    expect(screen.getByText("ddg")).toBeDefined();
    expect(screen.getByText("Search summary")).toBeDefined();

    rerender(
        <SessionRightPane
            pane={{
                mode: "step",
                step: makeStep({
                    id: "s-custom",
                    toolName: "grep",
                    argument: "foo",
                    isError: true,
                    detail: { kind: "output", text: "err" },
                }),
            }}
            onSelectTreeRow={onSelectTreeRow}
            onSaveLabel={onSaveLabel}
            {...NO_PARAMS}
            onClose={onClose}
        />,
    );
    expect(screen.getByText("grep")).toBeDefined();
    expect(screen.getByText("Failed")).toBeDefined();

    rerender(
        <SessionRightPane
            pane={{
                mode: "step",
                step: makeStep({
                    id: "s-ok",
                    toolName: "bash",
                    argument: "pwd",
                    isError: false,
                    detail: { kind: "output", text: "/work" },
                }),
            }}
            onSelectTreeRow={onSelectTreeRow}
            onSaveLabel={onSaveLabel}
            {...NO_PARAMS}
            onClose={onClose}
        />,
    );
    expect(screen.getByText("/work")).toBeDefined();

    rerender(
        <SessionRightPane
            pane={{ mode: "code", code: "plain", language: "" }}
            onSelectTreeRow={onSelectTreeRow}
            onSaveLabel={onSaveLabel}
            {...NO_PARAMS}
            onClose={onClose}
        />,
    );
    expect(
        screen.getByRole("heading", { level: 2, name: "Code" }),
    ).toBeDefined();

    const rows: SessionTreeRow[] = [
        {
            id: "u1",
            kind: "question",
            title: "Question",
            label: "tag-1",
            rails: ["tee"],
            hasTopSpine: false,
            onPath: true,
            isLeaf: false,
        },
        {
            id: "a1",
            kind: "answer",
            title: "",
            meta: "08:09",
            rails: ["bar"],
            hasTopSpine: true,
            onPath: true,
            isLeaf: true,
        },
    ];
    rerender(
        <SessionRightPane
            pane={{ mode: "tree", rows, pathCount: 2 }}
            onSelectTreeRow={onSelectTreeRow}
            onSaveLabel={onSaveLabel}
            {...NO_PARAMS}
            onClose={onClose}
        />,
    );
    expect(screen.getByText("08:09")).toBeDefined();
    await user.click(
        screen.getByRole("button", { name: /^Question\s*tag-1/u }),
    );
    expect(onSelectTreeRow).toHaveBeenCalledWith("u1");

    rerender(
        <ComposerDock
            state={{
                kind: "failure",
                actions: ["retry", "switchModel"],
                retryModel: "m1",
                onRetry: vi.fn<() => void>(),
                onSwitchModel: vi.fn<() => void>(),
                onOpenProviderSettings: vi.fn<() => void>(),
                onNewSession: vi.fn<() => void>(),
            }}
        />,
    );
    expect(screen.getByRole("button", { name: "Retry with m1" })).toBeDefined();
    expect(screen.getByRole("button", { name: "Switch model" })).toBeDefined();
});

it("renders web hits that share a URL without a duplicate key warning", () => {
    const consoleError = vi.spyOn(console, "error");

    render(
        <SessionRightPane
            pane={{
                mode: "step",
                step: makeStep({
                    detail: {
                        kind: "web",
                        hits: [
                            {
                                title: "First excerpt",
                                url: "https://h.test",
                                snippet: "",
                            },
                            {
                                title: "Second excerpt",
                                url: "https://h.test",
                                snippet: "",
                            },
                        ],
                    },
                }),
            }}
            onSelectTreeRow={vi.fn<(id: string) => void>()}
            onSaveLabel={vi.fn<(id: string, label: string) => void>()}
            {...NO_PARAMS}
            onClose={vi.fn<() => void>()}
        />,
    );

    expect(screen.getByText("First excerpt")).toBeDefined();
    expect(screen.getByText("Second excerpt")).toBeDefined();
    expect(consoleError).not.toHaveBeenCalled();
});

it("shows the advanced parameter pane and its empty state", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn<() => void>();
    render(
        <SessionRightPane
            pane={{ mode: "params" }}
            onSelectTreeRow={vi.fn<(id: string) => void>()}
            onSaveLabel={vi.fn<(id: string, label: string) => void>()}
            {...NO_PARAMS}
            onClose={onClose}
        />,
    );

    expect(
        screen.getByRole("heading", { level: 2, name: "Advanced parameters" }),
    ).toBeDefined();
    expect(
        screen.getByText("No optional advanced parameters for this model."),
    ).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalledOnce();
});

it("resolves inspected steps from liveTurn and closes when the step disappears", () => {
    const userMsg = create(MessageSchema, {
        id: "u1",
        role: MessageRole.USER,
        status: MessageStatus.DONE,
    });
    const settledStep = makeStep({ id: "s-settled" });
    const settledTurn: ConversationTurn = {
        id: "u0",
        userMessage: userMsg,
        finalReply: undefined,
        steps: [settledStep],
        open: false,
    };
    const liveStep = makeStep({ id: "s-live" });
    const liveTurn: ConversationTurn = {
        id: "u1",
        userMessage: userMsg,
        finalReply: undefined,
        steps: [liveStep],
        open: true,
    };
    const conversation = { settledTurns: [settledTurn], liveTurn };
    const { result } = renderHook(() =>
        useSessionRightPane("c1", conversation, [userMsg], "u1"),
    );

    act(() => {
        result.current.openStep("s-live");
    });
    expect(result.current.activePane).toEqual({ mode: "step", step: liveStep });

    act(() => {
        result.current.openStep("s-missing");
    });
    expect(result.current.activePane).toBeUndefined();
});
