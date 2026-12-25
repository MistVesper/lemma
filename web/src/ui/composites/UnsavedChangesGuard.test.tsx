import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { createMemoryRouter, Link, RouterProvider } from "react-router";
import { expect, it, vi } from "vitest";

import { useUnsavedGuard } from "../hooks/useUnsavedGuard";
import { UnsavedChangesGuard } from "./UnsavedChangesGuard";

const DESCRIPTION = "The edits will be lost.";

function Form({ onLeave }: { onLeave: () => void }) {
    const [text, setText] = useState("");
    const { guardLeave, guard } = useUnsavedGuard(text !== "");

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

it("holds a route change back without a pending leave", async () => {
    const user = userEvent.setup();
    const router = createMemoryRouter([
        {
            path: "/",
            element: (
                <>
                    <Link to="/other">Leave</Link>
                    <UnsavedChangesGuard
                        unsaved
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
    expect(unloadPrevented()).toBe(false);
});

it("prevents closing the page only while edits are unsaved", async () => {
    const user = userEvent.setup();
    render(<Form onLeave={() => {}} />);
    expect(unloadPrevented()).toBe(false);

    await user.type(screen.getByLabelText("Text"), "a");
    expect(unloadPrevented()).toBe(true);

    await user.clear(screen.getByLabelText("Text"));
    expect(unloadPrevented()).toBe(false);
});
