import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { DrawerLayout } from "@/ui";

import type { SessionTreeRow } from "../session-tree";
import { SessionTreePane } from "./SessionTreePane";

const ROWS: SessionTreeRow[] = [
    {
        id: "n1",
        kind: "question",
        title: "Explain architecture",
        label: "main",
        meta: "14:00",
        rails: [],
        hasTopSpine: false,
        onPath: true,
        isLeaf: false,
    },
    {
        id: "n2",
        kind: "answer",
        title: "Summary of crates",
        rails: ["tee"],
        hasTopSpine: true,
        onPath: false,
        isLeaf: true,
    },
    {
        id: "n3",
        kind: "question",
        title: "Alternative approach",
        rails: ["bar", "empty"],
        hasTopSpine: true,
        onPath: false,
        isLeaf: false,
    },
];

it("supports WAI-ARIA tree keyboard navigation, search filtering, and inline label editing", async () => {
    const user = userEvent.setup();
    const onSelectRow = vi.fn<(id: string) => void>();
    const onSaveLabel = vi.fn<(id: string, label: string) => void>();
    const onClose = vi.fn<() => void>();

    render(
        <SessionTreePane
            rows={ROWS}
            pathCount={2}
            onSelectRow={onSelectRow}
            onSaveLabel={onSaveLabel}
            onClose={onClose}
        />,
    );

    expect(screen.getByText("tree")).toBeDefined();
    expect(
        screen.getByRole("heading", { level: 2, name: "Session tree" }),
    ).toBeDefined();
    expect(screen.getByRole("tree", { name: "Session tree" })).toBeDefined();
    expect(screen.getByText("2 paths")).toBeDefined();

    const treeItems = screen.getAllByRole("treeitem");
    expect(treeItems).toHaveLength(3);
    expect(treeItems[0]?.getAttribute("aria-selected")).toBe("true");
    expect(treeItems[1]?.getAttribute("aria-selected")).toBe("false");
    expect(treeItems[0]?.tabIndex).toBe(0);
    expect(treeItems[1]?.tabIndex).toBe(-1);

    treeItems[0]?.focus();
    await user.keyboard("{ArrowDown}");
    expect(document.activeElement).toBe(treeItems[1]);
    await user.keyboard("{End}");
    expect(document.activeElement).toBe(treeItems[2]);
    await user.keyboard("{Home}");
    expect(document.activeElement).toBe(treeItems[0]);
    await user.keyboard(" ");
    expect(onSelectRow).toHaveBeenCalledWith("n1");

    const search = screen.getByRole("searchbox", { name: "Search tree…" });
    expect(search.getAttribute("aria-controls")).not.toBeNull();
    await user.click(search);
    await user.keyboard("{ArrowDown}{ArrowUp}{ArrowUp}{Enter}");
    expect(onSelectRow).toHaveBeenCalledWith("n3");

    await user.click(screen.getByRole("button", { name: "Questions" }));
    expect(screen.queryByText("Summary of crates")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Labeled" }));
    expect(screen.getByText("Explain architecture")).toBeDefined();
    expect(screen.queryByText("Alternative approach")).toBeNull();

    await user.click(screen.getByRole("button", { name: "All" }));
    await user.type(search, "crates");
    expect(screen.getByText("Summary of crates")).toBeDefined();

    await user.clear(search);
    await user.type(search, "main");
    expect(screen.getByText("Explain architecture")).toBeDefined();

    await user.clear(search);
    await user.type(search, "missing-node");
    expect(screen.getByText("No matching messages.")).toBeDefined();
    await user.keyboard("{ArrowDown}{Enter}");
    await user.clear(search);

    await user.click(screen.getByRole("button", { name: "Edit label" }));
    const editInput = screen.getByRole("textbox", { name: "Label…" });
    expect(document.activeElement).toBe(editInput);
    await user.type(editInput, "{Escape}");
    expect(screen.queryByRole("textbox", { name: "Label…" })).toBeNull();

    await user.type(search, "crates");
    await user.click(screen.getByRole("button", { name: "Label" }));
    await user.type(
        screen.getByRole("textbox", { name: "Label…" }),
        "branch-a{Enter}",
    );
    expect(onSaveLabel).toHaveBeenCalledWith("n2", "branch-a");

    await user.click(screen.getByRole("button", { name: "Summary of crates" }));
    expect(onSelectRow).toHaveBeenCalledWith("n2");

    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalledTimes(1);
});

it("clears a non-empty search on Escape before Escape closes the drawer, and marks parent rows expanded", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn<() => void>();
    render(
        <DrawerLayout
            drawerId="tree"
            onClose={onClose}
            drawer={
                <SessionTreePane
                    rows={ROWS}
                    pathCount={2}
                    onSelectRow={vi.fn<(id: string) => void>()}
                    onSaveLabel={vi.fn<(id: string, label: string) => void>()}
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
    expect(expanded).toEqual(["true", null, "true"]);

    const search = screen.getByRole("searchbox", { name: "Search tree…" });
    await user.type(search, "missing-node");
    await user.keyboard("{Escape}");
    expect(search).toHaveProperty("value", "");
    expect(screen.getAllByRole("treeitem")).toHaveLength(3);
    expect(onClose).not.toHaveBeenCalled();

    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);
});
