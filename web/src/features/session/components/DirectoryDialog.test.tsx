import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import type { CreateWorkspaceRequest } from "@/gen/wire/CreateWorkspaceRequest";
import type { DeleteWorkspaceRequest } from "@/gen/wire/DeleteWorkspaceRequest";
import type { ListDirectoriesReply } from "@/gen/wire/ListDirectoriesReply";
import type { ListDirectoriesRequest } from "@/gen/wire/ListDirectoriesRequest";
import type { Workspace } from "@/gen/wire/Workspace";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { rpcFailure } from "@/testing/engine";
import { listHostDirectories } from "@/testing/host-directories";
import { toast, Toaster } from "@/ui/primitives/sonner";

import { DirectoryDialog } from "./DirectoryDialog";

const rpc = vi.hoisted(() => ({
    listDirectories:
        vi.fn<(req: ListDirectoriesRequest) => Promise<ListDirectoriesReply>>(),
    listWorkspaces: vi.fn<() => Promise<Workspace[]>>(),
    createWorkspace:
        vi.fn<(req: CreateWorkspaceRequest) => Promise<Workspace>>(),
    deleteWorkspace: vi.fn<(req: DeleteWorkspaceRequest) => Promise<void>>(),
}));

vi.mock("@/rpc/clients", () => ({ sessionClient: rpc }));

const HOST = "C:\\work\\alpha";

const workspace = (name: string): Workspace => ({
    name,
    path: `C:\\lemma-data\\workspaces\\${name}`,
});
const DRAFTS = workspace("Drafts");
const NOTES = workspace("notes");

const dialogOf = (
    directories: string[],
    editable: boolean,
    onSave: (directories: string[]) => void,
    open = true,
) => (
    <>
        <Toaster />
        <DirectoryDialog
            open={open}
            directories={directories}
            editable={editable}
            saving={false}
            onSave={onSave}
            onClose={() => {}}
        />
    </>
);

const renderDialog = (directories: string[] = [], editable = true) => {
    const onSave = vi.fn<(directories: string[]) => void>();
    render(dialogOf(directories, editable, onSave));
    return { user: userEvent.setup(), onSave };
};

const button = (name: string) => screen.findByRole("button", { name });
const checkbox = (name: string) => screen.findByRole("checkbox", { name });
const nameInput = () =>
    screen.findByRole("textbox", { name: "Workspace name" });
const listedNames = () =>
    screen
        .queryAllByRole("checkbox")
        .map((element) => element.closest("li")?.textContent);

beforeEach(() => {
    vi.resetAllMocks();
    toast.dismiss();
    rpc.listDirectories.mockImplementation(listHostDirectories);
    rpc.listWorkspaces.mockResolvedValue([DRAFTS, NOTES]);
    rpc.deleteWorkspace.mockResolvedValue();
});

it("names bound workspaces and keeps the paths of host directories", async () => {
    renderDialog([NOTES.path, HOST], false);

    expect(screen.queryByText(NOTES.path)).toBeNull();
    expect(await screen.findByText("notes")).toBeDefined();
    expect(screen.getByText(HOST)).toBeDefined();
    expect(screen.queryByText(NOTES.path)).toBeNull();
    expect(screen.queryByRole("heading", { name: "Workspaces" })).toBeNull();
    expect(rpc.listDirectories).not.toHaveBeenCalled();
});

it("selects and unselects workspaces by name", async () => {
    const { user, onSave } = renderDialog([HOST]);
    const notes = await checkbox("notes");
    expect(notes.getAttribute("aria-checked")).toBe("false");

    await user.click(notes);
    expect(notes.getAttribute("aria-checked")).toBe("true");
    expect(await button("Remove notes")).toBeDefined();
    expect(screen.queryByText(NOTES.path)).toBeNull();
    await user.click(await checkbox("Drafts"));
    await user.click(notes);
    expect(notes.getAttribute("aria-checked")).toBe("false");
    await user.click(await button("Save"));

    expect(onSave).toHaveBeenCalledExactlyOnceWith([HOST, DRAFTS.path]);
});

it("creates workspaces, lists them by name, and selects them", async () => {
    rpc.listWorkspaces.mockResolvedValue([]);
    rpc.createWorkspace.mockImplementation(({ name }) =>
        Promise.resolve(workspace(name.trim())),
    );
    const { user, onSave } = renderDialog();
    expect(await screen.findByText("No workspaces yet")).toBeDefined();

    await user.type(await nameInput(), " notes {Enter}");
    await checkbox("notes");
    expect(await nameInput()).toHaveProperty("value", "");
    await user.type(await nameInput(), "Drafts");
    await user.click(await button("Create workspace"));
    await checkbox("Drafts");
    await user.type(await nameInput(), "zoo{Enter}");
    await checkbox("zoo");

    expect(rpc.createWorkspace.mock.calls).toEqual([
        [{ name: " notes " }],
        [{ name: "Drafts" }],
        [{ name: "zoo" }],
    ]);
    expect(listedNames()).toEqual(["Drafts", "notes", "zoo"]);
    await user.click(await button("Save"));
    expect(onSave).toHaveBeenCalledExactlyOnceWith([
        NOTES.path,
        DRAFTS.path,
        workspace("zoo").path,
    ]);
});

it("selects a created workspace once when its path is already bound", async () => {
    rpc.listWorkspaces.mockResolvedValue([DRAFTS]);
    rpc.createWorkspace.mockResolvedValue(NOTES);
    const { user } = renderDialog([NOTES.path]);

    await user.type(await nameInput(), "notes{Enter}");

    expect((await checkbox("notes")).getAttribute("aria-checked")).toBe("true");
    expect(
        screen.getAllByRole("button", { name: "Remove notes" }),
    ).toHaveLength(1);
    expect(await button("Save")).toHaveProperty("disabled", true);
});

it("explains a refused name beside the input and other failures in a toast", async () => {
    rpc.createWorkspace
        .mockRejectedValueOnce(
            rpcFailure({
                invalid_fields: [{ field: "workspace_name", rule: "taken" }],
            }),
        )
        .mockRejectedValueOnce(new RpcError(ENGINE_DISCONNECTED));
    const { user } = renderDialog();

    await user.type(await nameInput(), "notes{Enter}");
    expect((await screen.findByRole("alert")).textContent).toBe(
        "Workspace name is already taken",
    );
    expect((await nameInput()).getAttribute("aria-invalid")).toBe("true");
    expect(await nameInput()).toHaveProperty("value", "notes");

    await user.click(await button("Create workspace"));
    expect(
        await screen.findByText("Connection failed. Try again."),
    ).toBeDefined();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(await nameInput()).toHaveProperty("value", "notes");
    expect(listedNames()).toEqual(["Drafts", "notes"]);
});

it("deletes a workspace once confirmed and unselects it", async () => {
    const { user, onSave } = renderDialog([HOST]);
    await user.click(await checkbox("notes"));

    await user.click(await button("Delete workspace notes"));
    const asked = await screen.findByRole("alertdialog", {
        name: "Delete workspace notes?",
    });
    await user.click(within(asked).getByRole("button", { name: "Cancel" }));
    expect(rpc.deleteWorkspace).not.toHaveBeenCalled();

    await user.click(await button("Delete workspace notes"));
    await user.click(await button("Delete"));

    expect(rpc.deleteWorkspace).toHaveBeenCalledExactlyOnceWith({
        name: "notes",
    });
    await waitFor(() => {
        expect(listedNames()).toEqual(["Drafts"]);
    });
    expect(screen.queryByRole("button", { name: "Remove notes" })).toBeNull();
    await user.click(await checkbox("Drafts"));
    await user.click(await button("Save"));
    expect(onSave).toHaveBeenCalledExactlyOnceWith([HOST, DRAFTS.path]);
});

it("keeps a workspace that the engine refuses to delete", async () => {
    rpc.deleteWorkspace.mockRejectedValueOnce(rpcFailure("workspace_in_use"));
    const { user } = renderDialog([NOTES.path]);

    await user.click(await button("Delete workspace notes"));
    await user.click(await button("Delete"));

    expect(
        await screen.findByText(
            "A session uses this workspace. Remove it from the session or delete the session first.",
        ),
    ).toBeDefined();
    expect((await checkbox("notes")).getAttribute("aria-checked")).toBe("true");
    expect(await button("Remove notes")).toBeDefined();
});

it("lists the workspaces again after a failure", async () => {
    rpc.listWorkspaces.mockRejectedValueOnce(new RpcError(ENGINE_DISCONNECTED));
    const { user } = renderDialog();

    const section = within(
        await screen.findByRole("region", { name: "Workspaces" }),
    );
    expect(
        await section.findByText("Connection failed. Try again."),
    ).toBeDefined();
    await user.click(section.getByRole("button", { name: "Retry" }));

    expect(await checkbox("notes")).toBeDefined();
});

it("hides the host directories of a host that lets no start place be read", async () => {
    const name = "Directories on this device";
    const { unmount } = render(dialogOf([], true, () => {}));
    expect(await screen.findByRole("heading", { name })).toBeDefined();
    unmount();

    rpc.listDirectories.mockResolvedValue({ entries: [] });
    renderDialog();

    expect(await checkbox("notes")).toBeDefined();
    await waitFor(() => {
        expect(screen.queryByRole("heading", { name })).toBeNull();
    });
    expect(
        screen.queryByRole("button", { name: "Add current directory" }),
    ).toBeNull();
});

it("keeps workspace delete confirmation content during exit transition and confirms once", async () => {
    const { user } = renderDialog([HOST]);
    await user.click(await button("Delete workspace notes"));
    const asked = await screen.findByRole("alertdialog", {
        name: "Delete workspace notes?",
    });

    const cancelExit = new Animation(
        new KeyframeEffect(document.body, [{ opacity: 1 }, { opacity: 0 }], {
            duration: 60_000,
        }),
    );
    cancelExit.play();
    const cancelSpy = vi
        .spyOn(Element.prototype, "getAnimations")
        .mockReturnValue([cancelExit]);
    await user.click(within(asked).getByRole("button", { name: "Cancel" }));
    expect(
        screen.getByRole("alertdialog", { name: "Delete workspace notes?" }),
    ).toBeDefined();
    cancelExit.finish();
    cancelSpy.mockRestore();
    await waitFor(() => {
        expect(screen.queryByRole("alertdialog")).toBeNull();
    });

    await user.click(await button("Delete workspace notes"));
    const confirm = await button("Delete");
    const confirmExit = new Animation(
        new KeyframeEffect(document.body, [{ opacity: 1 }, { opacity: 0 }], {
            duration: 60_000,
        }),
    );
    confirmExit.play();
    const confirmSpy = vi
        .spyOn(Element.prototype, "getAnimations")
        .mockReturnValue([confirmExit]);
    await user.dblClick(confirm);
    confirmExit.finish();
    confirmSpy.mockRestore();

    expect(rpc.deleteWorkspace).toHaveBeenCalledExactlyOnceWith({
        name: "notes",
    });
});

it("skips host directory listing while closed and resets draft selection on reopen", async () => {
    const user = userEvent.setup();
    const onSave = vi.fn<(directories: string[]) => void>();
    const { rerender } = render(dialogOf([HOST], true, onSave, false));

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(rpc.listDirectories).not.toHaveBeenCalled();
    expect(rpc.listWorkspaces).not.toHaveBeenCalled();

    rerender(dialogOf([HOST], true, onSave, true));
    await user.click(await checkbox("notes"));
    expect(await button("Remove notes")).toBeDefined();

    const exit = new Animation(
        new KeyframeEffect(document.body, [{ opacity: 1 }, { opacity: 0 }], {
            duration: 60_000,
        }),
    );
    exit.play();
    const animations = vi
        .spyOn(Element.prototype, "getAnimations")
        .mockReturnValue([exit]);
    rerender(dialogOf([HOST], true, onSave, false));
    expect(screen.getByRole("button", { name: "Remove notes" })).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(onSave).not.toHaveBeenCalled();
    exit.finish();
    animations.mockRestore();

    await waitFor(() => {
        expect(screen.queryByRole("dialog")).toBeNull();
    });

    rerender(dialogOf([HOST], true, onSave, true));
    expect((await checkbox("notes")).getAttribute("aria-checked")).toBe(
        "false",
    );
    expect(screen.queryByRole("button", { name: "Remove notes" })).toBeNull();
    expect(await button("Save")).toHaveProperty("disabled", true);
});
