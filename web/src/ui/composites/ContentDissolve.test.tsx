import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";

import { ContentDissolve } from "./ContentDissolve";

const frame = () => screen.getByRole("textbox").parentElement;

const content = (key: string, label: string) => (
    <ContentDissolve contentKey={key}>
        <input aria-label={label} />
    </ContentDissolve>
);

it("replaces its content only for another key and fades in from then on", () => {
    const { rerender } = render(content("a", "First"));
    const first = screen.getByRole("textbox");
    expect(frame()?.dataset.replaced).toBeUndefined();

    rerender(content("a", "Renamed"));
    expect(screen.getByRole("textbox")).toBe(first);
    expect(frame()?.dataset.replaced).toBeUndefined();

    rerender(content("b", "Second"));
    expect(screen.getByRole("textbox")).not.toBe(first);
    expect(frame()?.dataset.replaced).toBe("");

    rerender(content("a", "First"));
    expect(frame()?.dataset.replaced).toBe("");
});
