import {
    act,
    render,
    renderHook,
    screen,
    waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeAll, beforeEach, expect, it, vi } from "vitest";

import type { FailureReason } from "@/gen/wire/FailureReason";
import type { ListDirectoriesReply } from "@/gen/wire/ListDirectoriesReply";
import type { ListDirectoriesRequest } from "@/gen/wire/ListDirectoriesRequest";
import type { Session } from "@/gen/wire/Session";
import type { SessionListFrame } from "@/gen/wire/SessionListFrame";
import type { SetSessionDirectoriesRequest } from "@/gen/wire/SetSessionDirectoriesRequest";
import type { Workspace } from "@/gen/wire/Workspace";
import { frameSource, rpcFailure } from "@/testing/engine";
import { listHostDirectories } from "@/testing/host-directories";
import { wireSession, wireSessionListFrame } from "@/testing/wire";
import { toast, Toaster } from "@/ui/primitives/sonner";
import { TooltipProvider } from "@/ui/primitives/tooltip";

import { refreshSessions } from "../store";
import { useWorkspaces } from "../useWorkspaces";
import { SessionDirectoryBadge } from "./SessionDirectoryBadge";

const rpc = vi.hoisted(() => ({
    watchSessions:
        vi.fn<(signal: AbortSignal) => AsyncIterable<SessionListFrame>>(),
    listDirectories:
        vi.fn<(req: ListDirectoriesRequest) => Promise<ListDirectoriesReply>>(),
    listWorkspaces: vi.fn<() => Promise<Workspace[]>>(),
    setSessionDirectories:
        vi.fn<(req: SetSessionDirectoriesRequest) => Promise<Session>>(),
}));

vi.mock("@/rpc/clients", () => ({ sessionClient: rpc }));

const ALPHA = "C:\\work\\alpha";
const BETA = "C:\\work\\beta";

const frames = frameSource<SessionListFrame>();

const bind = (...directories: string[]) =>
    act(async () => {
        frames.push(
            wireSessionListFrame([wireSession({ id: "c1", directories })]),
        );
        await Promise.resolve();
    });

const badge = (sessionId: string, editable: boolean) => (
    <TooltipProvider delay={0}>
        <Toaster />
        <SessionDirectoryBadge
            sessionId={sessionId}
            editable={editable}
        />
    </TooltipProvider>
);

const button = (name: string) => screen.findByRole("button", { name });

beforeAll(async () => {
    rpc.watchSessions.mockImplementationOnce(frames.watch);
    frames.push(wireSessionListFrame([], { reset: true }));
    await refreshSessions();
});

beforeEach(() => {
    vi.resetAllMocks();
    toast.dismiss();
    rpc.listDirectories.mockImplementation(listHostDirectories);
    rpc.listWorkspaces.mockResolvedValue([]);
    rpc.setSessionDirectories.mockImplementation(({ sessionId, directories }) =>
        Promise.resolve(wireSession({ id: sessionId, directories })),
    );
});

it.each([
    [[], "Default workspace"],
    [[ALPHA], "alpha"],
    [[ALPHA, BETA], "alpha +1"],
])("names the directories %j and lists their paths", async (paths, label) => {
    const user = userEvent.setup();
    await bind(...paths);
    render(badge("c1", true));

    await user.hover(await button(label));

    expect(await screen.findByText("Directories")).toBeDefined();
    for (const path of paths) {
        expect(screen.getByText(path)).toBeDefined();
    }
});

it("lists a workspace by its name instead of its path", async () => {
    const user = userEvent.setup();
    const notes = { name: "notes", path: "C:\\lemma-data\\workspaces\\notes" };
    rpc.listWorkspaces.mockResolvedValue([notes]);
    const { result: known } = renderHook(() => useWorkspaces());
    await act(() => known.current.refresh());
    await bind(ALPHA, notes.path);
    render(badge("c1", true));

    await user.hover(await button("alpha +1"));

    expect(await screen.findByText(ALPHA)).toBeDefined();
    expect(screen.getByText("notes")).toBeDefined();
    expect(screen.queryByText(notes.path)).toBeNull();
});

it("shows nothing for a session that is not listed", () => {
    render(badge("c9", true));

    expect(screen.queryByRole("button")).toBeNull();
});

it("rebinds an idle session and names the directories the engine lists", async () => {
    const user = userEvent.setup();
    await bind(BETA);
    render(badge("c1", true));

    await user.click(await button("beta"));
    expect(await button("Save")).toHaveProperty("disabled", true);
    await user.click(await button("C:\\"));
    await user.click(await button("work"));
    await user.click(await button("alpha"));
    await screen.findByText("No subdirectories");
    await user.click(await button("Add current directory"));
    await user.click(await button("Save"));

    expect(rpc.setSessionDirectories).toHaveBeenCalledExactlyOnceWith({
        sessionId: "c1",
        directories: [BETA, ALPHA],
    });
    await waitFor(() => {
        expect(screen.queryByRole("dialog")).toBeNull();
    });
    await bind(ALPHA, BETA);
    expect(await button("alpha +1")).toBeDefined();

    await user.click(await button("alpha +1"));
    await user.click(await button("Use default workspace"));
    await user.click(await button("Save"));
    expect(rpc.setSessionDirectories).toHaveBeenLastCalledWith({
        sessionId: "c1",
        directories: [],
    });
});

it.each([
    [
        "data_dir_forbidden",
        "This directory holds Lemma's internal data. Choose another one.",
    ],
    ["session_busy", "Wait for the current reply to finish"],
] satisfies [FailureReason, string][])(
    "keeps the dialog and its edits when the engine answers %s",
    async (reason, text) => {
        const user = userEvent.setup();
        rpc.setSessionDirectories.mockRejectedValueOnce(rpcFailure(reason));
        await bind(ALPHA, BETA);
        render(badge("c1", true));

        await user.click(await button("alpha +1"));
        await user.click(await button("Remove alpha"));
        await user.click(await button("Save"));

        expect(await screen.findByText(text)).toBeDefined();
        expect(
            screen.queryByRole("button", { name: "Remove alpha" }),
        ).toBeNull();
        expect(await button("Save")).toHaveProperty("disabled", false);
    },
);

it("only lists the directories while they cannot change", async () => {
    const user = userEvent.setup();
    await bind(ALPHA, BETA);
    const { rerender } = render(badge("c1", true));
    await user.click(await button("alpha +1"));
    await user.click(await button("Remove alpha"));

    rerender(badge("c1", false));

    const dialog = await screen.findByRole("dialog", { name: "Directories" });
    expect(dialog.textContent).toContain(ALPHA);
    expect(dialog.textContent).toContain(BETA);
    expect(
        screen
            .getAllByRole("button")
            .filter((element) => dialog.contains(element))
            .map((element) => element.getAttribute("aria-label")),
    ).toEqual(["Close"]);
});

it("does not list host directories while the dialog stays closed", async () => {
    await bind(ALPHA);
    render(badge("c1", true));

    expect(await button("alpha")).toBeDefined();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(rpc.listDirectories).not.toHaveBeenCalled();
});
