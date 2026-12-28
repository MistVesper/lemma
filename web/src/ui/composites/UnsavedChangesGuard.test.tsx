import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { createMemoryRouter, Link, RouterProvider } from "react-router";
import { expect, it, vi } from "vitest";

import { useUnsavedGuard } from "../hooks/useUnsavedGuard";
import { UnsavedChangesGuard } from "./UnsavedChangesGuard";

const DESCRIPTION = "The edits will be lost.";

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
            <UnsavedChangesGuard
                {...guard}
                description={DESCRIPTION}
            />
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
                        description={DESCRIPTION}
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
