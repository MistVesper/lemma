import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { ConfirmDialog } from "./ConfirmDialog";

const renderDialog = () => {
    const onOpenChange = vi.fn<(open: boolean) => void>();
    const onConfirm = vi.fn<() => void>();
    render(
        <ConfirmDialog
            open
            onOpenChange={onOpenChange}
            title="Remove gpt-4o?"
            description="Requests can no longer use this model."
            confirmLabel="Remove"
            cancelLabel="Cancel"
            tone="destructive"
            onConfirm={onConfirm}
        />,
    );
    const dialog = within(
        screen.getByRole("alertdialog", { name: "Remove gpt-4o?" }),
    );
    return { user: userEvent.setup(), dialog, onOpenChange, onConfirm };
};

it("confirms without closing itself", async () => {
    const { user, dialog, onOpenChange, onConfirm } = renderDialog();

    expect(
        dialog.getByText("Requests can no longer use this model."),
    ).toBeDefined();
    await user.click(dialog.getByRole("button", { name: "Remove" }));

    expect(onConfirm).toHaveBeenCalledOnce();
    expect(onOpenChange).not.toHaveBeenCalled();
});

it("asks to close on Cancel and Escape without confirming", async () => {
    const { user, dialog, onOpenChange, onConfirm } = renderDialog();

    await user.click(dialog.getByRole("button", { name: "Cancel" }));
    await user.keyboard("{Escape}");

    expect(onOpenChange.mock.calls).toEqual([[false], [false]]);
    expect(onConfirm).not.toHaveBeenCalled();
});
