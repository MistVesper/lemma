import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { CommitUnit } from "./CommitUnit";

const renderUnit = () => {
    const onCommit = vi.fn<() => void>();
    render(
        <>
            <CommitUnit onCommit={onCommit}>
                <input aria-label="Key" />
                <button type="button">Show</button>
                <input aria-label="URL" />
            </CommitUnit>
            <p>Elsewhere</p>
            <input aria-label="Name" />
        </>,
    );
    return { onCommit, user: userEvent.setup() };
};

it("commits once the focus leaves every field of the unit", async () => {
    const { onCommit, user } = renderUnit();

    await user.click(screen.getByLabelText("Key"));
    await user.tab();
    await user.tab();
    expect(document.activeElement).toBe(screen.getByLabelText("URL"));
    expect(onCommit).not.toHaveBeenCalled();

    await user.tab();
    expect(onCommit).toHaveBeenCalledOnce();
});

it("commits on a click that focuses nothing", async () => {
    const { onCommit, user } = renderUnit();

    await user.click(screen.getByLabelText("Key"));
    await user.click(screen.getByText("Elsewhere"));

    expect(onCommit).toHaveBeenCalledOnce();
});

it("keeps typing open while another window takes the focus", async () => {
    const { onCommit, user } = renderUnit();
    await user.click(screen.getByLabelText("Key"));

    fireEvent.blur(screen.getByLabelText("Key"), { relatedTarget: null });

    expect(document.activeElement).toBe(screen.getByLabelText("Key"));
    expect(onCommit).not.toHaveBeenCalled();
});

it("commits on Enter in a field, outside a composition", async () => {
    const { onCommit, user } = renderUnit();
    const key = screen.getByLabelText("Key");
    await user.click(key);

    fireEvent.keyDown(key, { key: "Enter", isComposing: true });
    fireEvent.keyDown(key, { key: "Enter", keyCode: 229 });
    await user.keyboard("a");
    expect(onCommit).not.toHaveBeenCalled();

    await user.keyboard("{Enter}");
    expect(onCommit).toHaveBeenCalledOnce();

    await user.tab();
    await user.keyboard("{Enter}");
    expect(onCommit).toHaveBeenCalledOnce();
});
