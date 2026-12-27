import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";

import { Button } from "./button";

const cornersOf = (name: string) =>
    [...screen.getByRole("button", { name }).classList].filter((cls) =>
        cls.startsWith("rounded-"),
    );

it("blocks clicks, reports busy, and keeps focus while loading", async () => {
    const user = userEvent.setup();
    const onClick = vi.fn<() => void>();
    const { rerender } = render(<Button onClick={onClick}>Save</Button>);
    screen.getByRole("button", { name: "Save" }).focus();
    rerender(
        <Button
            loading
            onClick={onClick}
        >
            Save
        </Button>,
    );
    const button = screen.getByRole("button", { name: "Save" });

    expect(document.activeElement).toBe(button);
    await user.click(button);
    await user.keyboard("{Enter}");
    expect(onClick).not.toHaveBeenCalled();
    expect(button.getAttribute("aria-busy")).toBe("true");

    rerender(<Button onClick={onClick}>Save</Button>);
    await user.click(button);
    expect(onClick).toHaveBeenCalledOnce();
    expect(button.hasAttribute("aria-busy")).toBe(false);
});

it("stays disabled when asked", () => {
    render(<Button disabled>Save</Button>);

    expect(screen.getByRole("button", { name: "Save" })).toHaveProperty(
        "disabled",
        true,
    );
});

it("rounds small buttons less by default and every pill fully", () => {
    render(
        <>
            <Button size="xs">Small</Button>
            <Button
                size="xs"
                shape="pill"
            >
                Pill
            </Button>
        </>,
    );
    expect(cornersOf("Small")).toEqual(["rounded-sm"]);
    expect(cornersOf("Pill")).toEqual(["rounded-full"]);
});

it("colors only the icon of a success outcome", () => {
    render(
        <Button
            variant="outline"
            tone="success"
        >
            Check
        </Button>,
    );
    const { classList } = screen.getByRole("button", { name: "Check" });

    expect(classList.contains("[&_svg]:text-success")).toBe(true);
    expect(classList.contains("text-text")).toBe(true);
    expect(classList.contains("bg-fill")).toBe(true);
});
