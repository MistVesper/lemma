import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { UserEvent } from "@testing-library/user-event";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import type { Session } from "@/gen/wire/Session";
import type { SessionListFrame } from "@/gen/wire/SessionListFrame";
import type { TurnOutcome } from "@/gen/wire/TurnOutcome";
import type { Workspace } from "@/gen/wire/Workspace";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { frameSource, rpcFailure } from "@/testing/engine";
import type { FrameSource } from "@/testing/engine";
import { wireSession, wireSessionListFrame } from "@/testing/wire";
import { SidebarProvider } from "@/ui/primitives/sidebar";
import { Toaster } from "@/ui/primitives/sonner";
import { TooltipProvider } from "@/ui/primitives/tooltip";

import { stopSessionWatch, useSessionStore, useWorkspaceStore } from "../store";
import { SessionList } from "./SessionList";

const rpc = vi.hoisted(() => ({
    renameSession:
        vi.fn<(req: { id: string; title: string }) => Promise<Session>>(),
    deleteSession: vi.fn<(req: { id: string }) => Promise<void>>(),
    watchSessions:
        vi.fn<(signal: AbortSignal) => AsyncIterable<SessionListFrame>>(),
    listWorkspaces: vi.fn<() => Promise<Workspace[]>>(),
}));

vi.mock("@/rpc/clients", () => ({ sessionClient: rpc }));

const NOW = new Date(2026, 9, 31, 12, 0, 0).getTime();
const DAY = 24 * 60 * 60 * 1000;

const session = (
    id: string,
    title: string,
    ageMs?: number,
    directory?: string,
    extra?: { activeMessageId?: string },
) =>
    wireSession({
        id,
        title,
        ...(ageMs === undefined ? {} : { updatedAt: NOW - ageMs }),
        directories: directory === undefined ? [] : [directory],
        ...extra,
    });

const ended = (listed: Session, outcome: TurnOutcome): Session => ({
    ...listed,
    lastRun: { outcome, endedAt: NOW },
});

let frames: FrameSource<SessionListFrame>;

/** Answers the next watch with a list of `sessions`. */
const list = (...sessions: Session[]) => {
    frames = frameSource();
    frames.push(wireSessionListFrame(sessions, { reset: true }));
    rpc.watchSessions.mockImplementation(frames.watch);
};

const push = (sessions: Session[], deleted: string[] = []) =>
    act(async () => {
        frames.push(wireSessionListFrame(sessions, { deleted }));
        await Promise.resolve();
    });

const listElement = (props: Partial<ComponentProps<typeof SessionList>>) => (
    <TooltipProvider delay={0}>
        <Toaster />
        <SidebarProvider
            open
            onOpenChange={() => {}}
        >
            <SessionList
                activeSessionId="c1"
                onSelectSession={vi.fn<(id: string) => void>()}
                {...props}
            />
        </SidebarProvider>
    </TooltipProvider>
);

const renderList = (props: Partial<ComponentProps<typeof SessionList>> = {}) =>
    render(listElement(props));

const rowOf = (title: string) => screen.getByText(title).closest("button");
const finishedMark = (title: string) =>
    rowOf(title)?.querySelector('[data-tone="completion"]');

const isCurrent = (toggle: HTMLElement) =>
    toggle.querySelector('[aria-current="true"]') !== null;

const openActions = async (user: UserEvent, title: string) => {
    const row = (await screen.findByText(title)).closest("li");
    const trigger = row?.querySelector('[aria-label="More actions"]');
    if (!(trigger instanceof HTMLElement)) {
        throw new TypeError(`no actions for ${title}`);
    }
    await user.click(trigger);
};

const startRename = async (user: UserEvent, title: string) => {
    await openActions(user, title);
    await user.click(await screen.findByRole("menuitem", { name: "Rename" }));
    return screen.getByRole("textbox", { name: "Rename" });
};

beforeEach(() => {
    stopSessionWatch();
    vi.resetAllMocks();
    vi.useFakeTimers({ now: NOW, toFake: ["Date"] });
    useSessionStore.setState(useSessionStore.getInitialState());
    useWorkspaceStore.setState(useWorkspaceStore.getInitialState());
    rpc.listWorkspaces.mockResolvedValue([]);
    list(
        session("c1", "Trip plans", 0, "/work/alpha"),
        session("c2", "", DAY),
        session("c3", "Budget", 3 * DAY, "/work/alpha"),
        session("c4", "Old notes", 30 * DAY),
    );
    rpc.renameSession.mockImplementation(({ id, title }) =>
        Promise.resolve(session(id, title, 0, "/work/alpha")),
    );
    rpc.deleteSession.mockResolvedValue();
});

afterEach(() => {
    stopSessionWatch();
    vi.useRealTimers();
});

it("shows placeholders, then sessions grouped by directory with active markers", async () => {
    renderList();

    expect(screen.getByRole("status", { name: "Loading…" })).toBeDefined();
    expect(await screen.findByText("Trip plans")).toBeDefined();
    expect(
        screen
            .getAllByRole("button", { expanded: true })
            .map((button) => button.textContent),
    ).toEqual(["alpha", "Default workspace"]);
    expect(screen.getByText("New session")).toBeDefined();
    expect(
        screen.getByText("Trip plans").closest("button")?.dataset["active"],
    ).toBeDefined();
    expect(
        screen.getByText("Budget").closest("button")?.dataset["active"],
    ).toBeUndefined();
});

it("lists a session of several directories once, under the first, and counts the others", async () => {
    const user = userEvent.setup();
    list({
        ...session("c1", "Trip plans"),
        directories: ["/work/alpha", "/work/beta", "/work/gamma"],
    });

    renderList();

    expect(
        (await screen.findByRole("button", { name: "alpha" })).textContent,
    ).toBe("alpha");
    expect(screen.queryByRole("button", { name: "beta" })).toBeNull();
    const row = screen.getByRole("button", { name: /^Trip plans/u });
    expect(row.textContent).toContain("+2");
    await user.hover(row);
    expect(await screen.findByText("3 directories")).toBeDefined();
});

it("shows the path of a host directory on hover and none for a workspace", async () => {
    const user = userEvent.setup();
    const notes = { name: "notes", path: "/data/workspaces/notes" };
    rpc.listWorkspaces.mockResolvedValue([notes]);
    await useWorkspaceStore.getState().refresh();
    list(
        session("c1", "Trip plans", 0, "/work/alpha"),
        session("c2", "Ideas", DAY, notes.path),
    );
    renderList();

    await user.hover(await screen.findByRole("button", { name: "alpha" }));
    expect(await screen.findByText("/work/alpha")).toBeDefined();

    await user.hover(screen.getByRole("button", { name: "notes" }));
    await expect(screen.findByText(notes.path)).rejects.toThrow(notes.path);
});

it("renders error state when initial load fails and recovers on Retry", async () => {
    const user = userEvent.setup();
    list(session("c1", "Trip plans", 0, "/work/alpha"));
    const offline = frameSource<SessionListFrame>();
    offline.fail(new RpcError(ENGINE_DISCONNECTED));
    rpc.watchSessions.mockImplementationOnce(offline.watch);

    renderList();

    expect(
        await screen.findByText("Connection failed. Try again."),
    ).toBeDefined();
    expect(screen.queryByRole("button", { name: "Copy details" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByText("Trip plans")).toBeDefined();
});

it("highlights the active new-session directory header and starts new sessions in directories", async () => {
    const user = userEvent.setup();
    const onNewInDirectory = vi.fn<(directories: string[]) => void>();
    renderList({
        activeSessionId: undefined,
        activeNewDirectory: "/work/alpha",
        isNewSessionView: true,
        onNewInDirectory,
    });

    const alphaToggle = await screen.findByRole("button", { name: "alpha" });
    const defaultToggle = screen.getByRole("button", {
        name: "Default workspace",
    });
    expect(isCurrent(alphaToggle)).toBe(true);
    expect(isCurrent(defaultToggle)).toBe(false);

    await user.click(
        screen.getByRole("button", { name: "New session in alpha" }),
    );
    await user.click(
        screen.getByRole("button", {
            name: "New session in Default workspace",
        }),
    );

    expect(onNewInDirectory).toHaveBeenNthCalledWith(1, ["/work/alpha"]);
    expect(onNewInDirectory).toHaveBeenNthCalledWith(2, []);
});

it("highlights Default workspace when new-session directory is undefined", async () => {
    renderList({ activeSessionId: undefined, isNewSessionView: true });

    const defaultToggle = await screen.findByRole("button", {
        name: "Default workspace",
    });
    expect(isCurrent(defaultToggle)).toBe(true);
});

it("lists all sessions in an open directory group and collapses or expands it", async () => {
    const user = userEvent.setup();
    list(
        session("s1", "One", 1000, "/work/many"),
        session("s2", "Two", 2000, "/work/many"),
        session("s3", "Three", 3000, "/work/many"),
        session("s4", "Four", 4000, "/work/many"),
        session("s5", "Five", 5000, "/work/many"),
        session("s6", "Six", 6000, "/work/many"),
    );
    renderList({ activeSessionId: undefined });

    expect(await screen.findByText("One")).toBeDefined();
    expect(screen.getByText("Five")).toBeDefined();
    expect(screen.getByText("Six")).toBeDefined();
    expect(screen.queryByRole("button", { name: "2 more" })).toBeNull();

    const toggle = screen.getByRole("button", { name: "many" });
    await user.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByText("One")).toBeNull();
    await user.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByText("Six")).toBeDefined();
});

it("renders running, failed, finished, and hover-time trailing indicators", async () => {
    const failed = session("err", "Errored", 0, "/work/s");
    const done = session("done", "Unseen", 0, "/work/s");
    const activeDone = session("activeDone", "ActiveDone", 0, "/work/s");
    list(
        session("live", "Live", 0, "/work/s", { activeMessageId: "m1" }),
        failed,
        done,
        activeDone,
        session("timed", "Timed", 0, "/work/t"),
        session("notime", "NoTime", undefined, "/work/t"),
    );

    renderList({ activeSessionId: "activeDone" });
    expect(await screen.findByText("Live")).toBeDefined();

    await push([
        ended(failed, {
            case: "error",
            value: { reason: "internal", detail: "" },
        }),
        ended(done, { case: "done" }),
        ended(activeDone, { case: "done" }),
    ]);

    expect(rowOf("Live")?.querySelector('[data-tone="live"]')).not.toBeNull();
    expect(screen.getByRole("button", { name: "Live Running" })).toBeDefined();
    expect(
        rowOf("Errored")?.querySelector('[data-tone="danger"]'),
    ).not.toBeNull();
    expect(
        screen.getByRole("button", { name: "Errored Last reply failed" }),
    ).toBeDefined();
    expect(finishedMark("Unseen")).not.toBeNull();
    expect(
        screen.getByRole("button", { name: "Unseen Unread reply" }),
    ).toBeDefined();
    expect(finishedMark("ActiveDone")).toBeNull();
    expect(
        screen.queryByRole("button", { name: /ActiveDone.*Unread reply/u }),
    ).toBeNull();
    expect(rowOf("Timed")?.textContent).toContain("12:00");
    expect(rowOf("NoTime")?.querySelector(".tabular-nums")).toBeNull();
});

it("clears the marker of an opened session and lists the sessions only once", async () => {
    const user = userEvent.setup();
    const onSelectSession = vi.fn<(id: string) => void>();
    const { rerender, unmount } = render(listElement({ onSelectSession }));

    await screen.findByText("Budget");
    await push([
        ended(session("c3", "Budget", 0, "/work/alpha"), { case: "done" }),
    ]);
    expect(finishedMark("Budget")).not.toBeNull();
    expect(
        screen.getByRole("button", { name: "Budget Unread reply" }),
    ).toBeDefined();

    await user.click(screen.getByText("Budget"));
    expect(onSelectSession).toHaveBeenCalledWith("c3");
    rerender(listElement({ activeSessionId: "c3" }));
    expect(finishedMark("Budget")).toBeNull();
    expect(
        screen.queryByRole("button", { name: /Budget.*Unread reply/u }),
    ).toBeNull();

    unmount();
    renderList();
    await screen.findByText("Budget");
    expect(rpc.watchSessions).toHaveBeenCalledOnce();
});

it("renames via dialog and keeps the trimmed title", async () => {
    const user = userEvent.setup();
    renderList();

    const input = await startRename(user, "Budget");
    await user.clear(input);
    await user.type(input, "  2027 budget ");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await push([session("c3", "2027 budget", 0, "/work/alpha")]);

    expect(await screen.findByText("2027 budget")).toBeDefined();
    expect(screen.queryByRole("textbox", { name: "Rename" })).toBeNull();
    expect(rpc.renameSession).toHaveBeenCalledWith({
        id: "c3",
        title: "2027 budget",
    });
});

it("keeps the title when Cancel closes rename", async () => {
    const user = userEvent.setup();
    renderList();

    await startRename(user, "Budget");
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(await screen.findByText("Budget")).toBeDefined();
    expect(rpc.renameSession).not.toHaveBeenCalled();
});

it("keeps the title when unchanged title submits", async () => {
    const user = userEvent.setup();
    renderList();

    const input = await startRename(user, "Budget");
    await user.type(input, "{Enter}");

    expect(await screen.findByText("Budget")).toBeDefined();
    expect(rpc.renameSession).not.toHaveBeenCalled();
});

it("preserves rename input during exit transition and resets draft on reopen", async () => {
    const user = userEvent.setup();
    renderList();

    const input = await startRename(user, "Budget");
    await user.clear(input);
    await user.type(input, "Temporary draft");

    const exit = new Animation(
        new KeyframeEffect(document.body, [{ opacity: 1 }, { opacity: 0 }], {
            duration: 60_000,
        }),
    );
    exit.play();
    const animations = vi
        .spyOn(Element.prototype, "getAnimations")
        .mockReturnValue([exit]);
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(
        screen.getByRole<HTMLInputElement>("textbox", { name: "Rename" }).value,
    ).toBe("Temporary draft");
    exit.finish();
    animations.mockRestore();

    await vi.waitFor(() => {
        expect(screen.queryByRole("textbox", { name: "Rename" })).toBeNull();
    });

    const reopened = await startRename(user, "Budget");
    expect(reopened).toHaveProperty("value", "Budget");
});

it("submits a blank title and shows the engine violation inline", async () => {
    const user = userEvent.setup();
    rpc.renameSession.mockRejectedValue(
        rpcFailure(
            { invalid_fields: [{ field: "session_title", rule: "required" }] },
            "title must not be blank",
        ),
    );
    renderList();

    const input = await startRename(user, "Budget");
    await user.clear(input);
    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(rpc.renameSession).toHaveBeenCalledWith({ id: "c3", title: "" });
    expect(await screen.findByText("Title is required")).toBeDefined();
    expect(screen.getByRole("textbox", { name: "Rename" })).toBeDefined();
    await user.click(screen.getByRole("button", { name: "Copy details" }));
    expect(await navigator.clipboard.readText()).toBe(
        "title must not be blank",
    );
});

it("reports a failed rename and keeps the dialog open", async () => {
    const user = userEvent.setup();
    rpc.renameSession.mockRejectedValue(new RpcError(ENGINE_DISCONNECTED));
    renderList();

    const input = await startRename(user, "Budget");
    await user.type(input, "!{Enter}");

    expect(
        await screen.findByText("Connection failed. Try again."),
    ).toBeDefined();
    expect(screen.getByRole("textbox", { name: "Rename" })).toBeDefined();
});

it("shows nothing when a rename was canceled", async () => {
    const user = userEvent.setup();
    rpc.renameSession.mockRejectedValue(
        new DOMException("canceled", "AbortError"),
    );
    renderList();

    const input = await startRename(user, "Budget");
    await user.type(input, "!{Enter}");

    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByRole("textbox", { name: "Rename" })).toBeDefined();
});

it("deletes a session once, only after confirmation", async () => {
    const user = userEvent.setup();
    renderList();

    await openActions(user, "Old notes");
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    await user.click(await screen.findByRole("button", { name: "Cancel" }));
    expect(rpc.deleteSession).not.toHaveBeenCalled();

    await openActions(user, "Old notes");
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    const confirm = await screen.findByRole("button", { name: "Delete" });
    const exit = new Animation(
        new KeyframeEffect(document.body, [{ opacity: 1 }, { opacity: 0 }], {
            duration: 60_000,
        }),
    );
    exit.play();
    const animations = vi
        .spyOn(Element.prototype, "getAnimations")
        .mockReturnValue([exit]);
    await user.dblClick(confirm);
    exit.finish();
    animations.mockRestore();

    await push([], ["c4"]);
    await vi.waitFor(() => {
        expect(screen.queryByText("Old notes")).toBeNull();
        expect(screen.queryByText("Delete session?")).toBeNull();
    });
    expect(rpc.deleteSession).toHaveBeenCalledOnce();
    expect(rpc.deleteSession).toHaveBeenCalledWith({ id: "c4" });
});

it("reports a failed delete and keeps the session", async () => {
    const user = userEvent.setup();
    rpc.deleteSession.mockRejectedValue(new RpcError(ENGINE_DISCONNECTED));
    renderList();

    await openActions(user, "Old notes");
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    const confirm = await screen.findByRole("button", { name: "Delete" });
    const exit = new Animation(
        new KeyframeEffect(document.body, [{ opacity: 1 }, { opacity: 0 }], {
            duration: 60_000,
        }),
    );
    exit.play();
    const animations = vi
        .spyOn(Element.prototype, "getAnimations")
        .mockReturnValue([exit]);
    await user.dblClick(confirm);
    exit.finish();
    animations.mockRestore();

    expect(
        (await screen.findAllByText("Connection failed. Try again.")).length,
    ).toBeGreaterThan(0);
    expect(rpc.deleteSession).toHaveBeenCalledOnce();
    expect(rpc.deleteSession).toHaveBeenCalledWith({ id: "c4" });
    expect(screen.getByText("Old notes")).toBeDefined();
});

it("saves a rename once and closes only the dialog that sent it", async () => {
    const user = userEvent.setup();
    const slow = Promise.withResolvers<Session>();
    rpc.renameSession.mockReturnValueOnce(slow.promise);
    renderList();

    const input = await startRename(user, "Budget");
    await user.type(input, "!{Enter}{Enter}");
    const saving = screen.getByRole("button", { name: "Save" });
    expect(saving.getAttribute("aria-busy")).toBe("true");
    await user.click(saving);
    expect(rpc.renameSession).toHaveBeenCalledOnce();

    await user.click(screen.getByRole("button", { name: "Cancel" }));
    const other = await startRename(user, "Old notes");
    await user.type(other, " kept");
    await act(async () => {
        slow.resolve(session("c3", "Budget!", 0, "/work/alpha"));
        await slow.promise;
    });

    expect(screen.getByRole("textbox", { name: "Rename" })).toBe(other);
    expect(other).toHaveProperty("value", "Old notes kept");
    expect(
        screen.getByRole("button", { name: "Save" }).getAttribute("aria-busy"),
    ).toBeNull();
    await user.click(screen.getByRole("button", { name: "Save" }));
    await vi.waitFor(() => {
        expect(screen.queryByRole("textbox", { name: "Rename" })).toBeNull();
    });
    expect(rpc.renameSession.mock.calls).toEqual([
        [{ id: "c3", title: "Budget!" }],
        [{ id: "c4", title: "Old notes kept" }],
    ]);
});

it("reports the failure of a rename whose dialog was closed", async () => {
    const user = userEvent.setup();
    const slow = Promise.withResolvers<Session>();
    rpc.renameSession.mockReturnValueOnce(slow.promise);
    renderList();

    const input = await startRename(user, "Budget");
    await user.type(input, "!{Enter}");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    const other = await startRename(user, "Old notes");
    slow.reject(rpcFailure("session_controlled_elsewhere"));

    expect(
        await screen.findByText(
            "Another window controls this session. Take over to make changes.",
        ),
    ).toBeDefined();
    expect(screen.getByRole("textbox", { name: "Rename" })).toBe(other);
});
