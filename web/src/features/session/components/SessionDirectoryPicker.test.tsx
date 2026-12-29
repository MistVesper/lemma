import { act, render, renderHook, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { DeleteWorkspaceRequest } from "@/gen/wire/DeleteWorkspaceRequest";
import type { ListDirectoriesReply } from "@/gen/wire/ListDirectoriesReply";
import type { ListDirectoriesRequest } from "@/gen/wire/ListDirectoriesRequest";
import type { Workspace } from "@/gen/wire/Workspace";
import { listHostDirectories } from "@/testing/host-directories";
import { Toaster } from "@/ui/primitives/sonner";
import { TooltipProvider } from "@/ui/primitives/tooltip";

import { useNewSessionDirectories } from "../useSessionDirectories";
import { useWorkspaces } from "../useWorkspaces";
import { SessionDirectoryPicker } from "./SessionDirectoryPicker";

const rpc = vi.hoisted(() => ({
    listDirectories:
        vi.fn<(req: ListDirectoriesRequest) => Promise<ListDirectoriesReply>>(),
    listWorkspaces: vi.fn<() => Promise<Workspace[]>>(),
    deleteWorkspace: vi.fn<(req: DeleteWorkspaceRequest) => Promise<void>>(),
}));

vi.mock("@/rpc/clients", () => ({ sessionClient: rpc }));

const NOTES = { name: "notes", path: "C:\\lemma-data\\workspaces\\notes" };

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
const labels = () =>
    screen.getAllByRole("option").map((item) => item.textContent);

beforeEach(() => {
    rpc.listDirectories.mockImplementation(listHostDirectories);
    rpc.listWorkspaces.mockResolvedValue([]);
    rpc.deleteWorkspace.mockResolvedValue();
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
    await option(/alpha/u);
    const listed = labels();
    await user.click(await option(/beta/u));
    expect(labels()).toEqual(listed);
    await user.click(await option(/alpha/u));
    expect(selection.current.directories).toEqual([
        "/work/alpha",
        "/work/beta",
    ]);
    expect((await option(/alpha/u)).getAttribute("aria-selected")).toBe("true");

    await user.click(await option(/alpha/u));
    expect(selection.current.directories).toEqual(["/work/beta"]);

    await user.click(await option(/^Default workspace$/u));
    expect(selection.current.directories).toEqual([]);
    await user.keyboard("{Escape}");
    expect(await button("Default workspace")).toBeDefined();
});

it("notes a filter without matches", async () => {
    const { user } = renderPicker();

    await user.click(await button("Default workspace"));
    await user.type(
        await screen.findByRole("combobox", { name: "Filter directories…" }),
        "zzz",
    );

    expect(await screen.findByText("No matching directories")).toBeDefined();
});

it("shows the path of a host directory and only the name of a workspace", async () => {
    rpc.listWorkspaces.mockResolvedValue([NOTES]);
    localStorage.setItem(
        "lemma.recentDirectories",
        JSON.stringify([NOTES.path, "/work/beta"]),
    );
    const { user } = renderPicker();
    const { result: known } = renderHook(() => useWorkspaces());
    await act(() => known.current.refresh());

    await user.click(await button("Default workspace"));

    expect((await option(/\/work\/beta/u)).textContent).toContain("beta");
    expect((await option(/notes/u)).textContent).toBe("notes");
});

it("drops a deleted workspace from the selection and the recent directories without a save", async () => {
    rpc.listWorkspaces.mockResolvedValue([NOTES]);
    localStorage.setItem(
        "lemma.recentDirectories",
        JSON.stringify([NOTES.path, "/work/beta"]),
    );
    const { user, selection } = renderPicker();
    act(() => selection.current.selectDirectories([NOTES.path]));

    await user.click(await button("notes"));
    await user.click(await button("Choose directory"));
    await user.click(await button("Delete workspace notes"));
    await user.click(await button("Delete"));
    expect(await screen.findByText("No workspaces yet")).toBeDefined();
    await user.click(await button("Cancel"));

    expect(selection.current.directories).toEqual([]);
    expect(selection.current.recentDirectories).toEqual(["/work/beta"]);
    await user.click(await button("Default workspace"));
    expect(await option(/beta/u)).toBeDefined();
    expect(screen.queryByRole("option", { name: /notes/u })).toBeNull();
});

it("binds directories of the host once the dialog is saved", async () => {
    const { user, selection } = renderPicker();
    act(() => selection.current.selectDirectories(["/work/alpha"]));

    await user.click(await button("alpha"));
    await user.click(await button("Choose directory"));
    expect(await screen.findByRole("dialog")).toBeDefined();
    await user.click(await button("C:\\"));
    await user.click(await button("work"));
    await user.click(await button("beta"));
    await screen.findByText("No subdirectories");
    await user.click(await button("Add current directory"));
    await user.click(await button("Remove alpha"));
    expect(selection.current.directories).toEqual(["/work/alpha"]);
    await user.click(await button("Save"));

    expect(selection.current.directories).toEqual(["C:\\work\\beta"]);
    expect(screen.queryByRole("dialog")).toBeNull();

    await user.click(await button("beta"));
    await user.click(await button("Choose directory"));
    await user.click(await button("Use default workspace"));
    await user.click(await button("Cancel"));
    expect(selection.current.directories).toEqual(["C:\\work\\beta"]);
});

it("does not list host directories while the directory dialog stays closed", async () => {
    const { user } = renderPicker();

    expect(await button("Default workspace")).toBeDefined();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(rpc.listDirectories).not.toHaveBeenCalled();

    await user.click(await button("Default workspace"));
    await option(/alpha/u);
    expect(rpc.listDirectories).not.toHaveBeenCalled();
});
