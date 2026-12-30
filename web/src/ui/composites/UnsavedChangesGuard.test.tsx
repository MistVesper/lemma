import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { createMemoryRouter, Link, RouterProvider } from "react-router";
import { expect, it, vi } from "vitest";

import { useUnsavedGuard } from "../hooks/useUnsavedGuard";
import { UnsavedChangesGuard } from "./UnsavedChangesGuard";

const DESCRIPTION = "Unsaved changes on this page will be lost.";

const refuse = () => Promise.resolve(false);

function Form({
    onLeave,
    save = refuse,
}: {
    onLeave: () => void;
    save?: () => Promise<boolean>;
}) {
    const [text, setText] = useState("");
    const { guardLeave, guard } = useUnsavedGuard({
        exist: () => text !== "",
        save,
        discard: () => setText(""),
    });

    return (
        <>
            <input
                aria-label="Text"
                value={text}
                onChange={(event) => setText(event.target.value)}
            />
            <button
                type="button"
                onClick={() => guardLeave(onLeave)}
            >
                Leave
            </button>
            <UnsavedChangesGuard {...guard} />
        </>
    );
}

const answer = async (name: "Discard" | "Keep editing") => {
    const user = userEvent.setup();
    expect(
        await screen.findByRole("alertdialog", {
            name: "Discard unsaved changes?",
        }),
    ).toBeDefined();
    expect(screen.getByText(DESCRIPTION)).toBeDefined();
    await user.click(screen.getByRole("button", { name }));
    await waitFor(() => {
        expect(screen.queryByRole("alertdialog")).toBeNull();
    });
};

const unloadPrevented = () =>
    !window.dispatchEvent(new Event("beforeunload", { cancelable: true }));

it("holds a leave back until the edits are discarded", async () => {
    const user = userEvent.setup();
    const onLeave = vi.fn<() => void>();
    render(<Form onLeave={onLeave} />);
    const leave = screen.getByRole("button", { name: "Leave" });

    await user.click(leave);
    expect(onLeave).toHaveBeenCalledOnce();
    expect(screen.queryByRole("alertdialog")).toBeNull();

    await user.type(screen.getByLabelText("Text"), "a");
    await user.click(leave);
    await answer("Keep editing");
    expect(onLeave).toHaveBeenCalledOnce();

    await user.click(leave);
    await answer("Discard");
    expect(onLeave).toHaveBeenCalledTimes(2);
});

it("leaves without asking once the edits are saved", async () => {
    const user = userEvent.setup();
    const onLeave = vi.fn<() => void>();
    const saving = Promise.withResolvers<boolean>();
    render(
        <Form
            onLeave={onLeave}
            save={() => saving.promise}
        />,
    );

    await user.type(screen.getByLabelText("Text"), "a");
    await user.click(screen.getByRole("button", { name: "Leave" }));
    expect(onLeave).not.toHaveBeenCalled();
    saving.resolve(true);

    await waitFor(() => {
        expect(onLeave).toHaveBeenCalledOnce();
    });
    expect(screen.queryByRole("alertdialog")).toBeNull();
});

it("saves before a route change and asks only when the save is refused", async () => {
    const user = userEvent.setup();
    const save = vi
        .fn<() => Promise<boolean>>()
        .mockResolvedValue(true)
        .mockResolvedValueOnce(false)
        .mockResolvedValueOnce(false);
    const discard = vi.fn<() => void>();
    const router = createMemoryRouter([
        {
            path: "/",
            element: (
                <>
                    <Link to="/other">Leave</Link>
                    <UnsavedChangesGuard
                        edits={{ exist: () => true, save, discard }}
                    />
                </>
            ),
        },
        { path: "/other", element: <p>Other page</p> },
    ]);
    render(<RouterProvider router={router} />);

    await user.click(screen.getByRole("link", { name: "Leave" }));
    await answer("Keep editing");
    expect(router.state.location.pathname).toBe("/");

    await user.click(screen.getByRole("link", { name: "Leave" }));
    await answer("Discard");
    expect(await screen.findByText("Other page")).toBeDefined();
    expect(discard).toHaveBeenCalledOnce();
    expect(unloadPrevented()).toBe(false);

    await router.navigate("/");
    await user.click(await screen.findByRole("link", { name: "Leave" }));
    expect(await screen.findByText("Other page")).toBeDefined();
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(save).toHaveBeenCalledTimes(3);
});

it("saves and holds the page while it closes with unsaved edits", async () => {
    const user = userEvent.setup();
    const save = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
    render(
        <Form
            onLeave={() => {}}
            save={save}
        />,
    );
    expect(unloadPrevented()).toBe(false);

    await user.type(screen.getByLabelText("Text"), "a");
    expect(save).not.toHaveBeenCalled();
    expect(unloadPrevented()).toBe(true);
    expect(save).toHaveBeenCalledOnce();

    await user.clear(screen.getByLabelText("Text"));
    expect(unloadPrevented()).toBe(false);
});

/** A form with two leaves whose saves the test settles in any order. */
function TwoLeaves({
    onFirst,
    onSecond,
    save,
}: {
    onFirst: () => void;
    onSecond: () => void;
    save: () => Promise<boolean>;
}) {
    const { guardLeave, guard } = useUnsavedGuard({
        exist: () => true,
        save,
        discard: () => {},
    });

    return (
        <>
            <button
                type="button"
                onClick={() => guardLeave(onFirst)}
            >
                First
            </button>
            <button
                type="button"
                onClick={() => guardLeave(onSecond)}
            >
                Second
            </button>
            <UnsavedChangesGuard {...guard} />
        </>
    );
}

const renderTwoLeaves = async () => {
    const user = userEvent.setup();
    const first = Promise.withResolvers<boolean>();
    const second = Promise.withResolvers<boolean>();
    const onFirst = vi.fn<() => void>();
    const onSecond = vi.fn<() => void>();
    render(
        <TwoLeaves
            onFirst={onFirst}
            onSecond={onSecond}
            save={vi
                .fn<() => Promise<boolean>>()
                .mockReturnValueOnce(first.promise)
                .mockReturnValueOnce(second.promise)}
        />,
    );
    await user.click(screen.getByRole("button", { name: "First" }));
    await user.click(screen.getByRole("button", { name: "Second" }));
    return { first, second, onFirst, onSecond };
};

const settle = async (
    saving: PromiseWithResolvers<boolean>,
    stored: boolean,
) => {
    await act(async () => {
        saving.resolve(stored);
        await saving.promise;
    });
};

it("runs only the latest leave when both saves succeed", async () => {
    const { first, second, onFirst, onSecond } = await renderTwoLeaves();

    await settle(second, true);
    await settle(first, true);

    expect(onSecond).toHaveBeenCalledOnce();
    expect(onFirst).not.toHaveBeenCalled();
});

it("asks for the latest leave alone when an earlier save settles late", async () => {
    const { first, second, onFirst, onSecond } = await renderTwoLeaves();

    await settle(first, false);
    expect(screen.queryByRole("alertdialog")).toBeNull();
    await settle(second, false);
    await answer("Discard");

    expect(onSecond).toHaveBeenCalledOnce();
    expect(onFirst).not.toHaveBeenCalled();
});

it("asks again for every route change after the user keeps editing", async () => {
    const user = userEvent.setup();
    const save = vi.fn<() => Promise<boolean>>().mockResolvedValue(false);
    const router = createMemoryRouter([
        {
            path: "/",
            element: (
                <>
                    <Link to="/other">Other</Link>
                    <Link to="/third">Third</Link>
                    <UnsavedChangesGuard
                        edits={{ exist: () => true, save, discard: () => {} }}
                    />
                </>
            ),
        },
        { path: "/other", element: <p>Other page</p> },
        { path: "/third", element: <p>Third page</p> },
    ]);
    render(<RouterProvider router={router} />);

    for (const name of ["Other", "Other", "Third"]) {
        // oxlint-disable-next-line no-await-in-loop -- each visit follows the answer to the one before
        await user.click(screen.getByRole("link", { name }));
        // oxlint-disable-next-line no-await-in-loop -- each visit follows the answer to the one before
        await answer("Keep editing");
        expect(router.state.location.pathname).toBe("/");
    }
    expect(save).toHaveBeenCalledTimes(3);

    await user.click(screen.getByRole("link", { name: "Third" }));
    await answer("Discard");
    expect(await screen.findByText("Third page")).toBeDefined();
});
