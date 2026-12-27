import { render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { expect, it } from "vitest";

import { ComposerFrame } from "./ComposerFrame";

const frame = (slots: { status?: ReactNode; overlay?: ReactNode }) => (
    <ComposerFrame
        input={<textarea aria-label="Message" />}
        footerStart={<button type="button">Options</button>}
        footerEnd={<button type="button">Send</button>}
        {...slots}
    />
);

const isInert = (element: HTMLElement) => element.closest("[inert]") !== null;

it("follows its status and removes it once it is absent", () => {
    const { rerender } = render(frame({ status: <span>Thinking</span> }));
    expect(screen.getByText("Thinking")).toBeDefined();

    rerender(frame({ status: <span>Replying</span> }));
    expect(screen.getByText("Replying")).toBeDefined();
    expect(screen.queryByText("Thinking")).toBeNull();

    rerender(frame({}));
    expect(screen.queryByText("Replying")).toBeNull();
});

it("blocks the input and footer under an overlay, and only them", () => {
    render(
        frame({
            status: <button type="button">Stop</button>,
            overlay: <button type="button">Take over</button>,
        }),
    );

    expect(isInert(screen.getByRole("textbox"))).toBe(true);
    expect(isInert(screen.getByRole("button", { name: "Send" }))).toBe(true);
    expect(isInert(screen.getByRole("button", { name: "Stop" }))).toBe(false);
    expect(isInert(screen.getByRole("button", { name: "Take over" }))).toBe(
        false,
    );
});
