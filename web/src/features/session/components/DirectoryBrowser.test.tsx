import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";

import type { ListDirectoriesReply } from "@/gen/wire/ListDirectoriesReply";
import type { ListDirectoriesRequest } from "@/gen/wire/ListDirectoriesRequest";
import { ENGINE_DISCONNECTED, RpcError } from "@/rpc/errors";
import { listHostDirectories } from "@/testing/host-directories";
import { toast, Toaster } from "@/ui/primitives/sonner";

import { DirectoryBrowser } from "./DirectoryBrowser";

const rpc = vi.hoisted(() => ({
    listDirectories:
        vi.fn<
            (
                req: ListDirectoriesRequest,
                signal: AbortSignal,
            ) => Promise<ListDirectoriesReply>
        >(),
}));

vi.mock("@/rpc/clients", () => ({ sessionClient: rpc }));

const renderBrowser = (selected: string[] = []) => {
    const onAdd = vi.fn<(directory: string) => void>();
    render(
        <>
            <Toaster />
            <DirectoryBrowser
                selected={selected}
                onAdd={onAdd}
            />
        </>,
    );
    return { user: userEvent.setup(), onAdd };
};

const button = (name: string) =>
    screen.findByRole<HTMLButtonElement>("button", { name });
const up = () => button("Parent directory");
const add = () => button("Add current directory");

beforeEach(() => {
    vi.resetAllMocks();
    toast.dismiss();
    rpc.listDirectories.mockImplementation(listHostDirectories);
});

it("enters subdirectories, adds the one on screen, and goes up to the drives", async () => {
    const { user, onAdd } = renderBrowser();

    expect(screen.getByRole("status", { name: "Loading…" })).toBeDefined();
    await user.click(await button("C:\\"));
    await user.click(await button("work"));
    await user.click(await button("alpha"));
    expect(await screen.findByText("No subdirectories")).toBeDefined();
    await user.click(await add());
    expect(onAdd).toHaveBeenCalledExactlyOnceWith("C:\\work\\alpha");

    await user.click(await up());
    expect(await button("beta")).toBeDefined();
    await user.click(await up());
    expect(await button("work")).toBeDefined();
    await user.click(await up());

    expect(await button("C:\\Users\\me")).toBeDefined();
    expect((await up()).disabled).toBe(true);
    expect((await add()).disabled).toBe(true);
    expect(rpc.listDirectories.mock.calls.map(([request]) => request)).toEqual([
        {},
        { path: "C:\\" },
        { path: "C:\\work" },
        { path: "C:\\work\\alpha" },
        { path: "C:\\work" },
        { path: "C:\\" },
        {},
    ]);
});

it("stops at the root of a host without drives", async () => {
    rpc.listDirectories
        .mockResolvedValueOnce({ current: "/home", parent: "/", entries: [] })
        .mockResolvedValueOnce({
            current: "/",
            entries: [{ name: "home", path: "/home" }],
        });
    const { user } = renderBrowser();

    await user.click(await up());

    expect(await button("home")).toBeDefined();
    expect((await up()).disabled).toBe(true);
    expect((await add()).disabled).toBe(false);
});

it("offers no second addition of a selected directory", async () => {
    const { user } = renderBrowser(["C:\\"]);

    await user.click(await button("C:\\"));

    await button("work");
    expect((await add()).disabled).toBe(true);
});

it("reports a refused directory and stays where it was", async () => {
    const { user } = renderBrowser();
    await user.click(await button("C:\\"));

    await user.click(await button("lemma-data"));

    expect(
        await screen.findByText(
            "This directory holds Lemma's internal data. Choose another one.",
        ),
    ).toBeDefined();
    expect(await button("work")).toBeDefined();
});

it("lists the start place again after a failure", async () => {
    rpc.listDirectories.mockRejectedValueOnce(
        new RpcError(ENGINE_DISCONNECTED),
    );
    const { user } = renderBrowser();

    expect(
        await screen.findByText("Connection failed. Try again."),
    ).toBeDefined();
    await user.click(await button("Retry"));

    expect(await button("C:\\")).toBeDefined();
});

it("drops the listing of a directory left before it arrived", async () => {
    const slow = Promise.withResolvers<ListDirectoriesReply>();
    const { user } = renderBrowser();
    await user.click(await button("C:\\"));
    await button("work");
    rpc.listDirectories.mockImplementationOnce((_request, signal) => {
        signal.addEventListener("abort", () =>
            slow.reject(new DOMException("left", "AbortError")),
        );
        return slow.promise;
    });

    await user.click(await button("lemma-data"));
    await user.click(await button("work"));

    expect(await button("alpha")).toBeDefined();
    await waitFor(() => {
        expect(
            screen
                .getByRole("region", { name: "Add directory" })
                .getAttribute("aria-busy"),
        ).toBe("false");
    });
    expect(screen.queryByText("Internal error")).toBeNull();
});

it("ignores the answer of a directory left before it arrived", async () => {
    const slow = Promise.withResolvers<ListDirectoriesReply>();
    const { user } = renderBrowser();
    await user.click(await button("C:\\"));
    await button("work");
    rpc.listDirectories.mockReturnValueOnce(slow.promise);

    await user.click(await button("lemma-data"));
    await user.click(await button("work"));
    expect(await button("alpha")).toBeDefined();
    await act(async () => {
        slow.resolve({
            current: "C:\\lemma-data",
            parent: "C:\\",
            entries: [{ name: "late", path: "C:\\lemma-data\\late" }],
        });
        await slow.promise;
    });

    expect(await button("alpha")).toBeDefined();
    expect(screen.queryByRole("button", { name: "late" })).toBeNull();
});
