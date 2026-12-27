import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { ListRow } from "./ListRow";

it("keeps row actions outside the control of the row", async () => {
    const user = userEvent.setup();
    const onOpen = vi.fn<() => void>();
    const onDelete = vi.fn<() => void>();
    render(
        <ListRow
            active
            leading={<span>shell</span>}
            title="npm test"
            description="Runs the unit tests"
            meta="1.2s"
            render={(props) => (
                <button
                    type="button"
                    {...props}
                    onClick={onOpen}
                />
            )}
            actions={
                <button
                    type="button"
                    onClick={onDelete}
                >
                    Delete
                </button>
            }
        />,
    );
    const row = screen.getByRole("button", { name: /npm test/u });

    expect(row.getAttribute("aria-current")).toBe("true");
    for (const text of ["shell", "Runs the unit tests", "1.2s"]) {
        expect(row.contains(screen.getByText(text))).toBe(true);
    }
    await user.click(screen.getByRole("button", { name: "Delete" }));
    expect(onDelete).toHaveBeenCalledOnce();
    expect(onOpen).not.toHaveBeenCalled();
    await user.click(row);
    expect(onOpen).toHaveBeenCalledOnce();
});
