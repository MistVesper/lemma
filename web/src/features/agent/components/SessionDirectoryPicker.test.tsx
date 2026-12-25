import { act, render, renderHook, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { useNewSessionDirectories } from "@/features/session";
import type { ListDirectoriesReply } from "@/gen/wire/ListDirectoriesReply";
import type { ListDirectoriesRequest } from "@/gen/wire/ListDirectoriesRequest";
import type { Workspace } from "@/gen/wire/Workspace";
import { listHostDirectories } from "@/testing/host-directories";
import { Toaster, TooltipProvider } from "@/ui";

import { SessionDirectoryPicker } from "./SessionDirectoryPicker";

const rpc = vi.hoisted(() => ({
    listDirectories:
        vi.fn<(req: ListDirectoriesRequest) => Promise<ListDirectoriesReply>>(),
    listWorkspaces: vi.fn<(signal: AbortSignal) => Promise<Workspace[]>>(),
}));

vi.mock("@/rpc/clients", () => ({ sessionClient: rpc }));

const renderPicker = () => {
    render(
        <TooltipProvider>
            <Toaster />
            <SessionDirectoryPicker />
        </TooltipProvider>,
    );
    const { result: selection } = renderHook(() => useNewSessionDirectories());
    return { user: userEvent.setup(), selection };
};

const button = (name: string) => screen.findByRole("button", { name });
const option = (name: RegExp) => screen.findByRole("option", { name });

beforeEach(() => {
    rpc.listDirectories.mockImplementation(listHostDirectories);
    rpc.listWorkspaces.mockResolvedValue([]);
    localStorage.setItem(
        "lemma.recentDirectories",
        JSON.stringify(["/work/alpha", "/work/beta"]),
    );
});

afterEach(() => {
    const { result } = renderHook(() => useNewSessionDirectories());
    act(() => result.current.selectDirectories([]));
    localStorage.clear();
});

it("binds none, one, or several recent directories", async () => {
    const { user, selection } = renderPicker();

    await user.click(await button("Default workspace"));
    await user.click(await option(/beta/u));
    await user.click(await button("beta"));
    await user.click(await option(/alpha/u));
    expect(selection.current.directories).toEqual([
        "/work/alpha",
        "/work/beta",
    ]);

    await user.click(await button("alpha +1"));
    expect((await option(/alpha/u)).getAttribute("aria-selected")).toBe("true");
    await user.click(await option(/alpha/u));
    expect(selection.current.directories).toEqual(["/work/beta"]);

    await user.click(await button("beta"));
    await user.click(await option(/^Default workspace$/u));
    expect(selection.current.directories).toEqual([]);
    expect(await button("Default workspace")).toBeDefined();
});

it("notes a filter without matches", async () => {
    const { user } = renderPicker();

    await user.click(await button("Default workspace"));
    await user.type(
        await screen.findByRole("searchbox", { name: "Filter directories…" }),
        "zzz",
    );

    expect(await screen.findByText("No matching directories.")).toBeDefined();
});

it("binds directories of the host once the dialog is saved", async () => {
    const { user, selection } = renderPicker();
    act(() => selection.current.selectDirectories(["/work/alpha"]));

    await user.click(await button("alpha"));
    await user.click(await button("Choose directory…"));
    expect(await screen.findByRole("dialog")).toBeDefined();
    await user.click(await button("C:\\"));
    await user.click(await button("work"));
    await user.click(await button("beta"));
    await screen.findByText("No subdirectories.");
    await user.click(await button("Add current directory"));
    await user.click(await button("Remove alpha"));
    expect(selection.current.directories).toEqual(["/work/alpha"]);
    await user.click(await button("Save"));

    expect(selection.current.directories).toEqual(["C:\\work\\beta"]);
    expect(screen.queryByRole("dialog")).toBeNull();

    await user.click(await button("beta"));
    await user.click(await button("Choose directory…"));
    await user.click(await button("Use default workspace"));
    await user.click(await button("Cancel"));
    expect(selection.current.directories).toEqual(["C:\\work\\beta"]);
});
