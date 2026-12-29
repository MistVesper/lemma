import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { TreeRow } from "@/gen/surface/TreeRow";
import type { ListMessagesReply } from "@/gen/wire/ListMessagesReply";
import type { Message } from "@/gen/wire/Message";
import { wireMessage, wireMessages } from "@/testing/wire";
import { DrawerLayout } from "@/ui/composites/DrawerLayout";

import { useActiveSessionStore } from "../store";
import { SessionTreePane } from "./SessionTreePane";

const rpc = vi.hoisted(() => ({
    listMessages: vi.fn<() => Promise<ListMessagesReply>>(),
    setMessageLabel: vi.fn<(req: object) => Promise<Message>>(),
}));

vi.mock("@/rpc/clients", async () => {
    const { executeWith } = await import("@/testing/engine");
    return { agentClient: { execute: executeWith(rpc) }, sessionClient: {} };
});

const CLOCK = new Date(2026, 9, 31, 14, 5).getTime();

const SUMMARY = wireMessage({
    id: "a1",
    parentId: "u1",
    role: "assistant",
    blocks: [{ case: "text", value: "Summary of crates" }],
    model: "gpt-5",
});

const MESSAGES = [
    wireMessage({
        id: "u1",
        role: "user",
        blocks: [{ case: "text", value: "Explain architecture" }],
        createdAt: CLOCK,
        label: "main",
    }),
    SUMMARY,
    wireMessage({
        id: "u2",
        role: "user",
        blocks: [{ case: "text", value: "Alternative approach" }],
    }),
    wireMessage({
        id: "a2",
        parentId: "u2",
        role: "assistant",
        status: "error",
        failure: { reason: "rate_limited", detail: "" },
    }),
];

const openTree = async () => {
    act(() => useActiveSessionStore.getState().open("s1", () => () => {}));
    await vi.waitFor(() => {
        expect(useActiveSessionStore.getState().tree()).toHaveLength(4);
    });
};

const itemTexts = () =>
    screen.queryAllByRole("treeitem").map((item) => item.textContent);

beforeEach(() => {
    vi.resetAllMocks();
    rpc.listMessages.mockResolvedValue(
        wireMessages({ messages: MESSAGES, leafId: "a1" }),
    );
});

afterEach(() => {
    act(() => useActiveSessionStore.getState().reset());
});

it("supports WAI-ARIA tree keyboard navigation, search filtering, and inline label editing", async () => {
    const user = userEvent.setup();
    const onSelectRow = vi.fn<(row: TreeRow) => void>();
    const onClose = vi.fn<() => void>();
    const selected = () => onSelectRow.mock.lastCall?.[0].id;
    await openTree();

    render(
        <SessionTreePane
            onSelectRow={onSelectRow}
            onClose={onClose}
        />,
    );

    expect(screen.getByRole("tree", { name: "Session tree" })).toBeDefined();
    expect(screen.getByText("2 paths")).toBeDefined();
    const treeItems = screen.getAllByRole("treeitem");
    expect(treeItems).toHaveLength(4);
    expect(treeItems[0]?.textContent).toMatch(/Explain architecturemain14:05/u);
    expect(treeItems[1]?.textContent).toMatch(/Summary of cratesgpt-5/u);
    expect(treeItems.map((item) => item.getAttribute("aria-selected"))).toEqual(
        ["true", "true", "false", "false"],
    );
    expect(treeItems.map((item) => item.tabIndex)).toEqual([0, -1, -1, -1]);

    treeItems[0]?.focus();
    await user.keyboard("{ArrowDown}");
    expect(document.activeElement).toBe(treeItems[1]);
    await user.keyboard("{End}");
    expect(document.activeElement).toBe(treeItems[3]);
    await user.keyboard("{Home}");
    expect(document.activeElement).toBe(treeItems[0]);
    await user.keyboard(" ");
    expect(selected()).toBe("u1");

    const search = screen.getByRole("searchbox", { name: "Search tree…" });
    await user.click(search);
    await user.keyboard("{ArrowDown}{ArrowUp}{ArrowUp}{Enter}");
    expect(selected()).toBe("a2");

    await user.click(screen.getByRole("button", { name: "Questions" }));
    expect(itemTexts()).toHaveLength(2);
    expect(screen.queryByText("Summary of crates")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Labeled" }));
    expect(itemTexts()).toHaveLength(1);
    await user.click(screen.getByRole("button", { name: "All" }));

    await user.type(search, "limiting");
    expect(itemTexts()).toHaveLength(1);
    await user.clear(search);
    await user.type(search, "main");
    expect(screen.getByText("Explain architecture")).toBeDefined();
    await user.clear(search);
    await user.type(search, "missing-node");
    expect(screen.getByText("No matching messages")).toBeDefined();
    await user.keyboard("{ArrowDown}{Enter}");
    await user.clear(search);

    await user.click(screen.getByRole("button", { name: "Edit label" }));
    const editInput = screen.getByRole("textbox", { name: "Label" });
    expect(document.activeElement).toBe(editInput);
    await user.type(editInput, "{Escape}");
    expect(screen.queryByRole("textbox", { name: "Label" })).toBeNull();

    rpc.setMessageLabel.mockResolvedValue({ ...SUMMARY, label: "branch-a" });
    await user.type(search, "crates");
    await user.click(screen.getByRole("button", { name: "Add label" }));
    await user.type(
        screen.getByRole("textbox", { name: "Label" }),
        "branch-a{Enter}",
    );
    expect(rpc.setMessageLabel).toHaveBeenCalledWith({
        sessionId: "s1",
        messageId: "a1",
        label: "branch-a",
    });
    await user.click(
        await screen.findByRole("button", { name: /Summary.*branch-a/u }),
    );
    expect(onSelectRow.mock.lastCall?.[0]).toMatchObject({
        id: "a1",
        kind: "answer",
    });

    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalledTimes(1);
});

it("clears a non-empty search on Escape before Escape closes the drawer, and marks parent rows expanded", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn<() => void>();
    await openTree();
    render(
        <DrawerLayout
            drawerId="tree"
            onClose={onClose}
            drawer={
                <SessionTreePane
                    onSelectRow={vi.fn<(row: TreeRow) => void>()}
                    onClose={onClose}
                />
            }
        >
            <p>conversation</p>
        </DrawerLayout>,
    );

    const expanded = screen
        .getAllByRole("treeitem")
        .map((item) => item.getAttribute("aria-expanded"));
    expect(expanded).toEqual(["true", null, "true", null]);

    const search = screen.getByRole("searchbox", { name: "Search tree…" });
    await user.type(search, "missing-node");
    await user.keyboard("{Escape}");
    expect(search).toHaveProperty("value", "");
    expect(screen.getAllByRole("treeitem")).toHaveLength(4);
    expect(onClose).not.toHaveBeenCalled();

    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);
});

it("scrolls the active row into view from the search field and the tree", async () => {
    const user = userEvent.setup();
    const scrollIntoView = vi
        .spyOn(HTMLElement.prototype, "scrollIntoView")
        .mockReturnValue();
    await openTree();
    render(
        <SessionTreePane
            onSelectRow={vi.fn<(row: TreeRow) => void>()}
            onClose={vi.fn<() => void>()}
        />,
    );
    const treeItems = screen.getAllByRole("treeitem");
    const search = screen.getByRole("searchbox", { name: "Search tree…" });

    await user.click(search);
    await user.keyboard("{ArrowDown}");
    expect(scrollIntoView).toHaveBeenLastCalledWith({ block: "nearest" });
    expect(scrollIntoView.mock.contexts.at(-1)).toBe(treeItems[1]);
    expect(document.activeElement).toBe(search);

    treeItems[1]?.focus();
    await user.keyboard("{End}");
    expect(scrollIntoView.mock.contexts.at(-1)).toBe(treeItems[3]);
    expect(document.activeElement).toBe(treeItems[3]);
    scrollIntoView.mockRestore();
});
